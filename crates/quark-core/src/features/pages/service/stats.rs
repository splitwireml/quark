//! Shares exact and pending page stats between the page and its follow-up.

use std::sync::atomic::Ordering;

use duckdb::Connection;
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::relation::builder::{BuiltQuery, fetch};
use crate::relation::request::QueryRequest;
use crate::relation::target::Resolved;
use crate::runtime::cache::stats::{StatsEntry, stats_key};
use crate::runtime::engine::Engine;

use super::super::queries::{compute_stats, pending_stats, probe_kept_rows, source_stats};

pub(super) fn load(
    engine: &Engine,
    conn: &Connection,
    resolved: &Resolved,
    request: &QueryRequest,
    (relation, params, built): (&str, &[Value], &BuiltQuery),
    key: String,
    allow_pending: bool,
) -> ApiResult<StatsEntry> {
    if let Some(stats) = engine.stats().get(&key)
        && (allow_pending
            || stats
                .columns
                .iter()
                .all(|column| column.null_fraction.is_some()))
    {
        return Ok(stats);
    }
    let unprocessable =
        |error: duckdb::Error| ApiError::unprocessable(format!("{}{error}", resolved.error_prefix));
    // Profile the projected source too: replacements can introduce nulls in any column.
    let source = if let Some(table) = resolved
        .rowid_table
        .as_ref()
        .filter(|_| !request.dedupe_columns.is_empty())
    {
        let source_key = stats_key(table, &[]);
        let cached = engine.stats().get(&source_key);
        Some(match cached {
            Some(stats) => stats,
            None => {
                engine
                    .counters
                    .count_queries
                    .fetch_add(1, Ordering::Relaxed);
                let stats = source_stats(conn, table, &resolved.columns).map_err(unprocessable)?;
                engine.stats().insert(source_key, stats.clone());
                stats
            }
        })
    } else {
        None
    };
    let mut inline_relation = None;
    if allow_pending
        && let Some(source) = source.as_ref().filter(|stats| stats.total_rows > 100_000)
        && let Some((kept, position)) = &built.kept
    {
        engine
            .counters
            .count_queries
            .fetch_add(1, Ordering::Relaxed);
        let (total_rows, rows) =
            probe_kept_rows(conn, kept, position, &built.params).map_err(unprocessable)?;
        let stats = pending_stats(total_rows, source);
        if stats.total_rows > 100 {
            // A concurrent follow-up may have completed while this page counted its rows.
            let mut cache = engine.stats();
            if let Some(exact) = cache.get(&key).filter(|entry| {
                entry
                    .columns
                    .iter()
                    .all(|column| column.null_fraction.is_some())
            }) {
                return Ok(exact);
            }
            cache.insert(key, stats.clone());
            return Ok(stats);
        }
        if let Some(table) = resolved.rowid_table.as_deref() {
            inline_relation = Some(fetch(table, &resolved.columns, &rows));
        }
    }
    engine
        .counters
        .count_queries
        .fetch_add(1, Ordering::Relaxed);
    let (relation, params) = inline_relation
        .as_deref()
        .map_or((relation, params), |rows| (rows, [].as_slice()));
    let stats = compute_stats(conn, relation, &resolved.columns, params, source.as_ref())
        .map_err(unprocessable)?;
    engine.stats().insert(key, stats.clone());
    Ok(stats)
}
