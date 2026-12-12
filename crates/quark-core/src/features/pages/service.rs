//! Executes one page of a dataset or SQL query: counts, null fractions and JSON rows.

use std::time::Instant;

use duckdb::Connection;
use duckdb::arrow::record_batch::RecordBatch;
use serde_json::{Map, Value};

use super::model::{Format, NullFractions, PageBody, PageMeta};
use super::queries::fetch_page;

use crate::error::{ApiError, ApiResult};
use crate::relation::builder::build_with_rowid;
use crate::relation::request::QueryRequest;
use crate::relation::target::{Target, resolve_query};
use crate::runtime::cache::results::{RESULTS_SCHEMA, ResultAction, drop_statement, is_plain_scan};
use crate::runtime::cache::stats::stats_key;
use crate::runtime::engine::Engine;
use crate::runtime::mount::ViewInfo;
use crate::shared::columns::ColumnMeta;
use crate::shared::encode::arrow::encode_page;
use crate::shared::encode::cell::cell_json;
use crate::shared::naming::page_count;

mod stats;

fn rows_json(batches: &[RecordBatch], columns: &[ColumnMeta]) -> Vec<Value> {
    let mut rows = Vec::with_capacity(batches.iter().map(RecordBatch::num_rows).sum());
    for batch in batches {
        for row in 0..batch.num_rows() {
            let object: Map<String, Value> = columns
                .iter()
                .zip(batch.columns())
                .map(|(meta, array)| {
                    let cell = cell_json(array.as_ref(), row, &meta.type_name, &chrono::Local);
                    (meta.name.clone(), cell)
                })
                .collect();
            rows.push(Value::Object(object));
        }
    }
    rows
}

/// Runs one page of `target` with the request's filters, sorts and dedupe applied, on `conn`.
/// The engine's caches are locked one entry at a time, never while a query runs.
pub fn run_page(
    engine: &Engine,
    conn: &Connection,
    target: &Target,
    request: &QueryRequest,
    format: Format,
) -> ApiResult<PageBody> {
    let started = Instant::now();
    request.validate()?;
    let resolved = resolve_query(
        conn,
        target,
        !request.dedupe_columns.is_empty(),
        !request.sorts.is_empty(),
        !request.filters.is_empty(),
    )?;
    let built = build_with_rowid(
        &resolved.table,
        &resolved.display_table,
        &resolved.columns,
        request,
        resolved.rowid_table.as_deref(),
    )?;
    let unprocessable =
        |error: duckdb::Error| ApiError::unprocessable(format!("{}{error}", resolved.error_prefix));

    let mut relation_params = resolved.lead.clone();
    relation_params.extend(built.params.iter().cloned());
    let params = if resolved.rowid_table.is_some() {
        built.params.clone()
    } else {
        relation_params.clone()
    };
    let relation_params = if request.dedupe_columns.is_empty() {
        &relation_params
    } else {
        &params
    };
    let has_controls = !request.filters.is_empty()
        || !request.sorts.is_empty()
        || !request.dedupe_columns.is_empty();
    // A scan with no controls reads its table or view as it is; a result table would only copy it.
    let is_plain = match &resolved.plain_sql {
        Some(sql) => {
            let mounted: Vec<ViewInfo> = engine
                .primary()
                .mounted
                .values()
                .flatten()
                .cloned()
                .collect();
            is_plain_scan(request, sql, &mounted)
        }
        None => !has_controls,
    };
    let result_key = stats_key(&built.ordered, &params);
    let action = if is_plain {
        ResultAction::ServeDirect
    } else {
        engine.results().note_request(&result_key)
    };
    let evicted = engine.results().take_dropped();
    if !evicted.is_empty() {
        let primary = engine.primary();
        for table in evicted {
            if let Err(error) = primary.conn.execute_batch(&drop_statement(&table)) {
                tracing::warn!(table, %error, "could not drop an evicted result table");
            }
        }
    }
    let saved = match &action {
        ResultAction::ServeFrom(table) => Some(format!("{RESULTS_SCHEMA}.{table}")),
        _ => None,
    };
    let saved_scan = saved.as_ref().map(|table| format!("SELECT * FROM {table}"));
    let (relation, ordered, bound) = match (&saved, &saved_scan) {
        (Some(table), Some(scan)) => (table.as_str(), scan.as_str(), [].as_slice()),
        _ => (
            built.relation.as_str(),
            built.ordered.as_str(),
            relation_params.as_slice(),
        ),
    };

    let stats = stats::load(
        engine,
        conn,
        &resolved,
        (relation, bound, &built),
        stats_key(&built.relation, relation_params),
        true,
    )?;
    let page = if saved.is_none() {
        built.page.as_deref()
    } else {
        None
    };
    let page_params = if saved.is_some() {
        &[]
    } else {
        params.as_slice()
    };
    let fetched = fetch_page(conn, ordered, page, &resolved.columns, page_params, request)
        .map_err(unprocessable)?;
    if let ResultAction::StartBuild(table) = &action {
        let primary = engine.primary();
        engine
            .results()
            .start_build(&primary.conn, &result_key, table, &built.ordered, params);
    }

    let sql = match resolved.plain_sql {
        Some(plain) if !has_controls => plain,
        _ => built.display,
    };
    let meta = PageMeta {
        columns: stats.columns,
        page: request.page,
        page_size: request.page_size,
        total_rows: stats.total_rows,
        // validate() guarantees page_size >= 1.
        total_pages: page_count(stats.total_rows, request.page_size.unsigned_abs()),
        elapsed_ms: (started.elapsed().as_secs_f64() * 1_000_000.0).round() / 1000.0,
        sql,
    };
    let Ok(Value::Object(mut body)) = serde_json::to_value(&meta) else {
        return Err(ApiError::internal("Internal error"));
    };
    match format {
        Format::Json => {
            let rows = rows_json(&fetched.batches, &resolved.columns);
            body.insert("rows".to_owned(), Value::Array(rows));
            Ok(PageBody::Json(Value::Object(body)))
        }
        Format::Arrow => encode_page(&fetched.schema, &fetched.batches, &resolved.columns, body)
            .map(PageBody::Arrow),
    }
}

/// Measures exact fractions and replaces any pending page stats under the same cache key.
pub fn run_null_fractions(
    engine: &Engine,
    conn: &Connection,
    target: &Target,
    request: &QueryRequest,
) -> ApiResult<NullFractions> {
    request.validate()?;
    let resolved = resolve_query(
        conn,
        target,
        !request.dedupe_columns.is_empty(),
        !request.sorts.is_empty(),
        !request.filters.is_empty(),
    )?;
    let built = build_with_rowid(
        &resolved.table,
        &resolved.display_table,
        &resolved.columns,
        request,
        resolved.rowid_table.as_deref(),
    )?;
    let mut params = if resolved.rowid_table.is_some() && !request.dedupe_columns.is_empty() {
        Vec::new()
    } else {
        resolved.lead.clone()
    };
    params.extend(built.params.iter().cloned());
    let stats = stats::load(
        engine,
        conn,
        &resolved,
        (&built.relation, &params, &built),
        stats_key(&built.relation, &params),
        false,
    )?;
    Ok(NullFractions {
        columns: stats.columns,
        total_rows: stats.total_rows,
    })
}

#[cfg(test)]
mod tests;
