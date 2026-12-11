//! Groups streamed worksheet cells into rows, charging text bytes before retaining their values.

use std::fs::File;
use std::io::BufReader;

use anyhow::Result;
use calamine::{DataRef, XlsxCellReader};

use super::text::count_cell_text;

/// One sheet row: its 0-based index and its non-empty cells as (0-based column, value).
pub(super) struct Row<'a> {
    pub(super) index: u32,
    pub(super) cells: Vec<(u32, DataRef<'a>)>,
}

/// One row in memory at a time, with one cell of lookahead charged only when first read.
pub(super) struct Rows<'a> {
    reader: XlsxCellReader<'a, BufReader<File>>,
    pending: Option<(u32, u32, DataRef<'a>)>,
    sheet: String,
    pub(super) remaining_text: u64,
    /// calamine fails when read again after the last cell.
    is_done: bool,
}

impl<'a> Rows<'a> {
    pub(super) fn new(
        reader: XlsxCellReader<'a, BufReader<File>>,
        sheet: &str,
        remaining_text: u64,
    ) -> Self {
        Self {
            reader,
            pending: None,
            sheet: sheet.to_owned(),
            remaining_text,
            is_done: false,
        }
    }

    pub(super) fn next_row(&mut self) -> Result<Option<Row<'a>>> {
        let mut row: Option<Row<'a>> = None;
        loop {
            let next = match self.pending.take() {
                Some(cell) => Some(cell),
                None if self.is_done => None,
                None => match self.reader.next_cell()? {
                    Some(cell) => {
                        let value = cell.get_value();
                        if !count_cell_text(value, &mut self.remaining_text, &self.sheet)? {
                            continue;
                        }
                        let (row, column) = cell.get_position();
                        Some((row, column, value.clone()))
                    }
                    None => None,
                },
            };
            let Some((index, column, value)) = next else {
                self.is_done = true;
                return Ok(row);
            };
            if row.as_ref().is_some_and(|current| current.index != index) {
                self.pending = Some((index, column, value));
                return Ok(row);
            }
            let row = row.get_or_insert_with(|| Row {
                index,
                cells: Vec::new(),
            });
            row.cells.push((column, value));
        }
    }
}
