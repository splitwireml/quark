//! Stages one workbook sheet as an all-text DuckDB table, following the `read_xlsx` rules in docs/plans/2026-10-13-xlsx-read-rules.md.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Seek};
use std::path::Path;

use anyhow::{Context, Result, bail};
use calamine::{DataRef, Reader, Xlsx};
use duckdb::{Connection, appender_params_from_iter};

use crate::shared::sql::quote_ident;

use self::check::check;
pub use self::check::{BUDGET, Budget};
pub(crate) use self::check::{WorkbookTooLarge, WorkbookUnsupported};
use self::rows::Rows;
pub(crate) use self::text::SheetTextTooLarge;
use self::text::{cell_text, column_letters};

type Book = Xlsx<BufReader<File>>;

/// The type `read_xlsx` declares for a column of date-styled cells; every other column is `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Declared {
    Date,
    Timestamp,
    Time,
    Other,
}

/// The type `read_xlsx` declares for a column from its first data cell. calamine does not
/// expose the number format of a date cell, so the value decides between date, timestamp and time.
fn declare(cell: &DataRef<'_>) -> Declared {
    let DataRef::DateTime(stamp) = cell else {
        return Declared::Other;
    };
    let value = stamp.as_f64();
    if stamp.is_duration() || value < 1.0 {
        Declared::Time
    } else if value.fract() != 0.0 {
        Declared::Timestamp
    } else {
        Declared::Date
    }
}

/// The sheet names of a workbook, in workbook order.
pub fn sheet_names(path: &Path) -> Result<Vec<String>> {
    let names = open(path, false)?.sheet_names();
    if names.is_empty() {
        bail!("Workbook has no sheets");
    }
    Ok(names)
}

/// The most cell text, in bytes, one import may stage across all its sheets (ledger L47, L54, L55):
/// one shared string can be referenced by any number of cells, and each reference is copied after
/// calamine. At 256 MiB an import peaks at about 1.4 GB footprint; the staged copies sit outside
/// DuckDB, and the heap they leave stays dirty from one sheet to the next.
pub(crate) const CELL_TEXT: u64 = 256 << 20;

/// Streams `sheet` into a new all-`VARCHAR` table `table` and returns each column's name and
/// declared type. The sheet's cell text is taken from `text_left`, the import's remaining budget.
pub fn stage_sheet(
    conn: &Connection,
    path: &Path,
    sheet: &str,
    table: &str,
    text_left: &mut u64,
) -> Result<Vec<(String, Declared)>> {
    stage_sheet_within(conn, path, sheet, table, text_left, FLUSH_TEXT).map(|(columns, _)| columns)
}

/// The most text the appender holds before it is flushed (review P1-1, ledger L53). DuckDB's
/// appender keeps its rows on its own heap, outside `memory_limit`; a flush moves them into
/// buffer-managed storage, which the limit covers and which spills to `duckdb-tmp`. It bounds the
/// appender, not the process: staging still peaks at about four times its text (SEC-18 residual).
const FLUSH_TEXT: u64 = 64 << 20;

/// [`stage_sheet`], failing with `SheetTextTooLarge` once the staged cell text passes `text_left`
/// bytes, and flushing the appender each time `flush_text` bytes have been appended since the last
/// flush. Also returns how many of those flushes it made.
fn stage_sheet_within(
    conn: &Connection,
    path: &Path,
    sheet: &str,
    table: &str,
    text_left: &mut u64,
    flush_text: u64,
) -> Result<(Vec<(String, Declared)>, u32)> {
    let mut book = open(path, true)?;
    let reader = book
        .worksheet_cells_reader(sheet)
        .with_context(|| format!("could not read sheet {sheet}"))?;
    let mut rows = Rows::new(reader, sheet, *text_left);
    let (first, first_column, last_column) = loop {
        let Some(row) = rows.next_row()? else {
            bail!("Sheet has no cells");
        };
        if let (Some(&(low, _)), Some(&(high, _))) = (row.cells.first(), row.cells.last()) {
            break (row, low, high);
        }
    };
    let width = sheet_width(first_column, last_column)?;
    let has_header = first.cells.len() == width
        && first
            .cells
            .iter()
            .all(|(_, cell)| matches!(cell, DataRef::String(_) | DataRef::SharedString(_)));
    let names = if has_header {
        header_names(&first.cells)
    } else {
        (first_column..=last_column)
            .map(|column| format!("{}{}", column_letters(column), first.index + 1))
            .collect()
    };
    let columns: Vec<_> = names
        .iter()
        .map(|name| quote_ident(name) + " VARCHAR")
        .collect();
    let create = format!(
        "CREATE TABLE {} ({})",
        quote_ident(table),
        columns.join(", ")
    );
    conn.execute_batch(&create)?;

    let mut declared = vec![Declared::Other; width];
    let mut is_first_data_row = true;
    let mut appender = conn.appender(table)?;
    let (mut unflushed, mut flushes) = (0u64, 0u32);
    let mut append = |cells: &[(u32, DataRef<'_>)]| -> Result<()> {
        let mut values: Vec<Option<String>> = vec![None; width];
        for (column, cell) in cells {
            let slot = (column.wrapping_sub(first_column)) as usize;
            if slot < width {
                values[slot] = cell_text(cell);
                if is_first_data_row {
                    declared[slot] = declare(cell);
                }
            }
        }
        is_first_data_row = false;
        appender.append_row(appender_params_from_iter(values.iter()))?;
        unflushed += values
            .iter()
            .flatten()
            .map(|text| text.len() as u64)
            .sum::<u64>();
        if unflushed >= flush_text {
            appender.flush()?;
            (unflushed, flushes) = (0, flushes + 1);
        }
        Ok(())
    };
    let mut expected = first.index + 1;
    if !has_header {
        append(&first.cells)?;
    }
    while let Some(row) = rows.next_row()? {
        let is_in_range = row
            .cells
            .iter()
            .any(|(at, _)| (first_column..=last_column).contains(at));
        if row.index != expected || !is_in_range {
            break;
        }
        append(&row.cells)?;
        expected += 1;
    }
    appender.flush()?;
    *text_left = rows.remaining_text;
    Ok((names.into_iter().zip(declared).collect(), flushes))
}

/// Product limit (L105 Q2): plan R7 measured 4,096 columns at 1,668 MB peak RSS;
/// 8,182 columns ran out of memory after 7.67 s at 1,902 MB.
const MAX_SHEET_COLUMNS: u32 = 4_096;

/// Width context over `WorkbookTooLarge`, preserving existing checks for that error type.
#[derive(Debug, thiserror::Error)]
#[error("Sheet exceeds Quark's limit of 4,096 columns")]
pub(crate) struct SheetTooWide;

/// The number of columns from `first` to `last`, 0-based, failing with `WorkbookTooLarge`
/// and `SheetTooWide` context past `MAX_SHEET_COLUMNS`.
fn sheet_width(first: u32, last: u32) -> Result<usize> {
    let width = last.checked_sub(first).and_then(|span| span.checked_add(1));
    match width {
        Some(width @ 1..=MAX_SHEET_COLUMNS) => Ok(width as usize),
        _ => Err(anyhow::Error::from(WorkbookTooLarge).context(SheetTooWide)),
    }
}

/// Checks the workbook, its sheets too when `with_sheets`, and hands calamine the same open file,
/// so the file checked is the file read.
fn open(path: &Path, with_sheets: bool) -> Result<Book> {
    let file = File::open(path).with_context(|| format!("could not open {}", path.display()))?;
    let mut reader = BufReader::new(file);
    check(&mut reader, BUDGET, with_sheets)?;
    reader.rewind()?;
    Xlsx::new(reader).context("could not read the workbook")
}

/// The longest header kept as a column name (ledger L39; Python keeps any length).
const MAX_HEADER: usize = 255;

/// Header cells as column names; a header over `MAX_HEADER` bytes becomes its column letter, and
/// a later name equal to an earlier one (ignoring case) gets `_<position>`.
fn header_names(cells: &[(u32, DataRef<'_>)]) -> Vec<String> {
    let mut used = HashSet::with_capacity(cells.len());
    (0..)
        .zip(cells)
        .map(|(position, (column, cell))| {
            let mut name = cell_text(cell).unwrap_or_default();
            if name.len() > MAX_HEADER {
                name = column_letters(*column);
            }
            if used.insert(name.to_lowercase()) {
                name
            } else {
                format!("{name}_{position}")
            }
        })
        .collect()
}

mod cells;
mod check;
#[cfg(test)]
pub(crate) mod fixtures;
mod parts;
mod rows;
mod runs;
mod strings;
mod styles;
#[cfg(test)]
mod tests;
mod text;
