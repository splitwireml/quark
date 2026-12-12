//! Writes one sheet as CSV: a header row, then every row through the export cell rules.

use std::io::Write;

use duckdb::Connection;

use super::service::{PreparedSheet, write_failed};
use super::stream::for_each_batch;
use crate::error::ApiResult;
use crate::relation::rows::select_list;
use crate::shared::encode::export::ExportCell;

/// Streams the sheet's rows into `output` as the Python `csv` writer would, and flushes it.
pub(super) fn write_csv(
    conn: &Connection,
    sheet: &PreparedSheet,
    output: &mut impl Write,
) -> ApiResult<()> {
    let mut buffer = String::with_capacity(64 * 1024);
    let single = sheet.columns.len() == 1;
    for (position, name) in sheet.header.iter().enumerate() {
        if position > 0 {
            buffer.push(',');
        }
        ExportCell::Text(name.clone()).append_csv_field(&mut buffer, single);
    }
    buffer.push_str("\r\n");
    output.write_all(buffer.as_bytes()).map_err(write_failed)?;

    let select = format!(
        "SELECT {} FROM ({})",
        select_list(&sheet.columns),
        sheet.sql
    );
    for_each_batch(conn, &select, |batch| {
        for row in 0..batch.num_rows() {
            buffer.clear();
            for (position, (meta, array)) in sheet.columns.iter().zip(batch.columns()).enumerate() {
                if position > 0 {
                    buffer.push(',');
                }
                ExportCell::append_csv_array(
                    &mut buffer,
                    array.as_ref(),
                    row,
                    &meta.type_name,
                    single,
                );
            }
            buffer.push_str("\r\n");
            output.write_all(buffer.as_bytes()).map_err(write_failed)?;
        }
        Ok(())
    })?;
    output.flush().map_err(write_failed)
}
