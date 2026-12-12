//! Imports a workbook once into a typed DuckDB cache file, with the column rules of `_xlsx_table` in the Python backend.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use duckdb::Connection;

use super::columnar_files::remove_partial;
use super::columnar_key::ColumnarKey;
use super::workbook::{CELL_TEXT, Declared, stage_sheet};
use crate::runtime::dirs::{Dirs, configure_spill, duckdb_config};
use crate::runtime::files::seal;
use crate::runtime::mount::engine_version;
use crate::shared::sql::quote_ident;

/// The name of the all-text table a sheet is staged in before its typed copy is made.
const STAGE: &str = "quark_stage";

/// At least this share of a column's non-blank texts must cast for the column to take that type.
const CAST_SHARE: f64 = 0.9;

/// Binding cost grows with the square of the batch; 16 bounds it on wide sheets (plan R7).
const MEASURE_BATCH_COLUMNS: usize = 16;

/// Imports run one at a time, so two callers never share one partial file.
static IMPORTING: Mutex<()> = Mutex::new(());

/// What `_xlsx_table` measures about one text column.
#[derive(Debug, Default)]
struct Ratios {
    filled: i64,
    numeric: Option<f64>,
    date: Option<f64>,
    timestamp: Option<f64>,
    has_time: bool,
    has_fraction: bool,
}

/// The cache key of `sheets` of the workbook at `path`: the file's identity plus the sheet list.
pub fn workbook_key(path: &Path, sheets: &[String]) -> io::Result<ColumnarKey> {
    let list = serde_json::to_string(sheets).map_err(io::Error::other)?;
    ColumnarKey::new(path, &format!("xlsx:{list}"), engine_version())
}

/// Imports `sheets` into the workbook's cache file unless it is already there, and returns its path.
pub fn import_workbook(path: &Path, sheets: &[String], cache_dir: &Path) -> Result<PathBuf> {
    let key = workbook_key(path, sheets).context("could not read the workbook")?;
    let file = key.final_path(cache_dir);
    let _turn = IMPORTING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if key.is_ready(cache_dir) {
        return Ok(file);
    }
    let partial = key.partial_path(cache_dir);
    fs::create_dir_all(cache_dir.join("columnar")).context("could not create the cache folder")?;
    remove_partial(&partial);
    if let Err(error) = build(path, sheets, cache_dir, &partial, CELL_TEXT) {
        remove_partial(&partial);
        return Err(error);
    }
    // Sealed before it is published, so no engine ever sees it writable (ledger L120).
    if let Err(error) = seal(&partial) {
        remove_partial(&partial);
        return Err(error).context("could not seal the workbook cache");
    }
    fs::rename(&partial, &file).context("could not publish the workbook cache")?;
    Ok(file)
}

/// The connection an import writes `partial` through, spilling under `cache_dir`.
fn import_connection(partial: &Path, cache_dir: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(partial, duckdb_config()?)
        .context("could not create the workbook cache")?;
    conn.execute_batch("SET memory_limit = '1GiB'; SET max_temp_directory_size = '32GiB'")?;
    let dirs = Dirs {
        data: cache_dir.to_owned(),
        cache: cache_dir.to_owned(),
    };
    configure_spill(&conn, &dirs)?;
    Ok(conn)
}

/// Stages and types each of `sheets`, all of them together staging at most `cell_text` bytes of
/// cell text (ledger L55): the heap one sheet leaves dirty is still there for the next.
fn build(
    path: &Path,
    sheets: &[String],
    cache_dir: &Path,
    partial: &Path,
    mut cell_text: u64,
) -> Result<()> {
    let conn = import_connection(partial, cache_dir)?;
    let stage = quote_ident(STAGE);
    for sheet in sheets {
        let columns = stage_sheet(&conn, path, sheet, STAGE, &mut cell_text)?;
        let ratios = measure(&conn, &columns)?;
        let selects: Vec<_> = columns
            .iter()
            .zip(&ratios)
            .map(|((name, declared), ratios)| column_expression(name, *declared, ratios))
            .collect();
        conn.execute_batch(&format!(
            "CREATE TABLE main.{} AS SELECT {} FROM {stage}; DROP TABLE {stage}",
            quote_ident(sheet),
            selects.join(", ")
        ))?;
    }
    conn.execute_batch("CHECKPOINT")?;
    conn.close()
        .map_err(|(_, error)| error)
        .context("could not close the workbook cache")
}

/// Bounds DuckDB's optimizer state even for an XFD-wide sheet: its expression hashes and
/// replacements are outside `memory_limit`, so one query for all columns can exhaust the host.
fn measure(conn: &Connection, columns: &[(String, Declared)]) -> Result<Vec<Ratios>> {
    let mut ratios = Vec::with_capacity(columns.len());
    for batch in columns.chunks(MEASURE_BATCH_COLUMNS) {
        ratios.extend(measure_batch(conn, batch)?);
    }
    let temporal: Vec<_> = columns
        .iter()
        .zip(&ratios)
        .enumerate()
        .filter(|(_, ((_, declared), ratio))| {
            *declared == Declared::Other && !ratio.numeric.is_some_and(|share| share >= CAST_SHARE)
        })
        .map(|(at, ((name, _), _))| (at, name))
        .collect();
    for batch in temporal.chunks(MEASURE_BATCH_COLUMNS) {
        let measures: Vec<_> = batch
            .iter()
            .map(|(at, name)| {
                let c = quote_ident(name);
                let filled = format!("NULLIF({}, 0)", ratios[*at].filled);
                format!(
                    "{}, {}, COUNT(*) FILTER (WHERE regexp_matches(TRIM({c}), '[T ]\\d{{1,2}}:'))",
                    ratio_sql(&c, "DATE", &filled),
                    ratio_sql(&c, "TIMESTAMP", &filled)
                )
            })
            .collect();
        let sql = format!("SELECT {} FROM {}", measures.join(", "), quote_ident(STAGE));
        conn.query_row(&sql, [], |row| {
            for (offset, (at, _)) in batch.iter().enumerate() {
                let base = offset * 3;
                ratios[*at].date = row.get(base)?;
                ratios[*at].timestamp = row.get(base + 1)?;
                ratios[*at].has_time = row.get::<_, i64>(base + 2)? > 0;
            }
            Ok(())
        })?;
    }
    Ok(ratios)
}

/// Filled count, numeric ratio and fractions, from one scan for a bounded batch.
fn measure_batch(conn: &Connection, columns: &[(String, Declared)]) -> Result<Vec<Ratios>> {
    let measures: Vec<_> = columns.iter().map(|(name, _)| measure_sql(name)).collect();
    let sql = format!("SELECT {} FROM {}", measures.join(", "), quote_ident(STAGE));
    Ok(conn.query_row(&sql, [], |row| {
        (0..columns.len())
            .map(|at| {
                let base = at * 3;
                Ok(Ratios {
                    filled: row.get(base)?,
                    numeric: row.get(base + 1)?,
                    has_fraction: row.get::<_, i64>(base + 2)? > 0,
                    ..Ratios::default()
                })
            })
            .collect::<duckdb::Result<Vec<_>>>()
    })?)
}

fn measure_sql(name: &str) -> String {
    let c = quote_ident(name);
    let filled = format!("COUNT(*) FILTER (WHERE {c} IS NOT NULL AND TRIM({c}) != '')");
    format!(
        "{filled}, {}, \
         COUNT(*) FILTER (WHERE TRY_CAST({c} AS DOUBLE) IS NOT NULL AND TRY_CAST({c} AS DOUBLE) != floor(TRY_CAST({c} AS DOUBLE)))",
        ratio_sql(&c, "DOUBLE", &format!("NULLIF({filled}, 0)"))
    )
}

fn ratio_sql(column: &str, kind: &str, filled: &str) -> String {
    format!(
        "CAST(COUNT(*) FILTER (WHERE TRY_CAST({column} AS {kind}) IS NOT NULL) * 1.0 / {filled} AS DOUBLE)"
    )
}

/// The select item that types one staged column, with Python's rules in Python's order.
fn column_expression(name: &str, declared: Declared, ratios: &Ratios) -> String {
    let c = quote_ident(name);
    let serial = format!("TIMESTAMP '1899-12-30' + TRY_CAST({c} AS DOUBLE) * INTERVAL 1 DAY");
    let is_enough = |ratio: Option<f64>| ratio.is_some_and(|share| share >= CAST_SHARE);
    let typed = match declared {
        Declared::Date if ratios.has_fraction => serial,
        Declared::Date => format!("CAST({serial} AS DATE)"),
        Declared::Timestamp => serial,
        Declared::Time => format!("CAST({serial} AS TIME)"),
        Declared::Other if is_enough(ratios.numeric) => format!("TRY_CAST({c} AS DOUBLE)"),
        Declared::Other if is_enough(ratios.timestamp) && ratios.has_time => {
            format!("TRY_CAST({c} AS TIMESTAMP)")
        }
        Declared::Other if is_enough(ratios.date) => format!("TRY_CAST({c} AS DATE)"),
        Declared::Other => c.clone(),
    };
    format!("{typed} AS {c}")
}

#[cfg(test)]
mod tests;
