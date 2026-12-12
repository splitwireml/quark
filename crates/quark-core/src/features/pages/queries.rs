//! SQL for one page: the row count with null fractions, and the page's rows as Arrow batches.

use duckdb::Connection;
use duckdb::arrow::datatypes::SchemaRef;
use duckdb::arrow::record_batch::RecordBatch;
use serde_json::Value;

use crate::relation::params::bind;
use crate::relation::request::QueryRequest;
use crate::relation::rows::select_list;
use crate::runtime::cache::stats::StatsEntry;
use crate::shared::columns::{ColumnMeta, ColumnSummary};
use crate::shared::sql::quote_ident;
use crate::shared::types::{is_numeric, profile_kind};

/// The page's Arrow schema and batches.
pub(super) struct Fetched {
    pub(super) schema: SchemaRef,
    pub(super) batches: Vec<RecordBatch>,
}

/// Counts can use storage metadata when a cache column has no nulls.
pub(super) fn source_stats(
    conn: &Connection,
    table: &str,
    columns: &[ColumnMeta],
) -> duckdb::Result<StatsEntry> {
    let counts = std::iter::once("count(*)".to_owned())
        .chain(
            columns
                .iter()
                .map(|meta| format!("count({})", quote_ident(&meta.name))),
        )
        .collect::<Vec<_>>()
        .join(", ");
    conn.query_row(&format!("SELECT {counts} FROM {table}"), [], |row| {
        let total_rows: u64 = row.get(0)?;
        let fractions = (0..columns.len())
            .map(|index| {
                let present: u64 = row.get(index + 1)?;
                Ok(if total_rows == 0 {
                    0.0
                } else {
                    (total_rows - present) as f64 / total_rows as f64
                })
            })
            .collect::<duckdb::Result<Vec<_>>>()?;
        Ok(StatsEntry {
            columns: summaries(columns, fractions),
            total_rows,
        })
    })
}

/// Counts every kept row while retaining at most 101 numeric rowids for an inline measurement.
pub(super) fn probe_kept_rows(
    conn: &Connection,
    kept: &str,
    position: &str,
    params: &[Value],
) -> duckdb::Result<(u64, String)> {
    conn.query_row(
        &format!("SELECT count(*), coalesce(array_to_string(min({position}, 101), ','), '') FROM ({kept})"),
        bind(params),
        |row| {
            let rows: String = row.get(1)?;
            // A rowid relation enables DuckDB's dynamic filter; a literal IN list scans payloads.
            Ok((row.get(0)?, format!("SELECT unnest([{rows}]::BIGINT[])")))
        },
    )
}

/// Marks nullable columns pending while preserving the exact kept-row count.
pub(super) fn pending_stats(total_rows: u64, source: &StatsEntry) -> StatsEntry {
    let mut columns = source.columns.clone();
    for column in &mut columns {
        if column.null_fraction != Some(0.0) {
            column.null_fraction = None;
        }
    }
    StatsEntry {
        columns,
        total_rows,
    }
}

/// Counts the relation's rows and measures each column's null fraction.
pub(super) fn compute_stats(
    conn: &Connection,
    relation: &str,
    columns: &[ColumnMeta],
    params: &[Value],
    source: Option<&StatsEntry>,
) -> duckdb::Result<StatsEntry> {
    // Selecting rows cannot introduce nulls into a source column that has none.
    let nullable: Vec<_> = columns
        .iter()
        .enumerate()
        .filter(|(index, meta)| {
            source.is_none_or(|stats| {
                stats.columns.get(*index).is_none_or(|column| {
                    column.name != meta.name || column.null_fraction != Some(0.0)
                })
            })
        })
        .collect();
    let aggregates = std::iter::once("count(*)".to_owned())
        .chain(nullable.iter().map(|(_, meta)| {
            format!(
                "avg(CASE WHEN {} IS NULL THEN 1.0 ELSE 0.0 END)",
                quote_ident(&meta.name)
            )
        }))
        .collect::<Vec<_>>()
        .join(", ");
    let (total_rows, measured) = conn.query_row(
        &format!("SELECT {aggregates} FROM {relation}"),
        bind(params),
        |row| {
            let measured = (0..nullable.len())
                .map(|index| Ok(row.get::<_, Option<f64>>(index + 1)?.unwrap_or(0.0)))
                .collect::<duckdb::Result<Vec<_>>>()?;
            Ok((row.get(0)?, measured))
        },
    )?;
    let mut null_fractions = vec![0.0; columns.len()];
    for ((index, _), fraction) in nullable.into_iter().zip(measured) {
        null_fractions[index] = fraction;
    }

    Ok(StatsEntry {
        columns: summaries(columns, null_fractions),
        total_rows,
    })
}

fn summaries(columns: &[ColumnMeta], null_fractions: Vec<f64>) -> Vec<ColumnSummary> {
    columns
        .iter()
        .zip(null_fractions)
        .map(|(meta, null_fraction)| ColumnSummary {
            name: meta.name.clone(),
            type_name: meta.type_name.clone(),
            numeric: is_numeric(&meta.type_name),
            profile_kind: profile_kind(&meta.type_name),
            null_fraction: Some(null_fraction),
        })
        .collect()
}

pub(super) fn fetch_page(
    conn: &Connection,
    ordered: &str,
    page: Option<&str>,
    columns: &[ColumnMeta],
    params: &[Value],
    request: &QueryRequest,
) -> duckdb::Result<Fetched> {
    let paging = [
        Value::from(request.page_size),
        Value::from((request.page - 1).saturating_mul(request.page_size)),
    ];
    let params: Vec<Value> = params.iter().cloned().chain(paging).collect();
    let select = select_list(columns);
    let query = match page {
        Some(page) => format!("SELECT {select} FROM ({page}) AS result"),
        None => format!("SELECT {select} FROM ({ordered}) AS result LIMIT ? OFFSET ?"),
    };
    let mut statement = conn.prepare(&query)?;
    let arrow = statement.query_arrow(bind(&params))?;
    let schema = arrow.get_schema();
    let batches = arrow.collect();
    Ok(Fetched { schema, batches })
}

#[cfg(test)]
mod tests;
