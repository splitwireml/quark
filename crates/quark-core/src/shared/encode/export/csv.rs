//! Renders export cells as the text Python's `csv` module writes.

use super::{ExportCell, export_cell, is_illegal_xml};
use crate::shared::literal::write_python_float_repr;
use crate::shared::types::is_timetz;
use chrono::{NaiveDateTime, NaiveTime, TimeDelta};
use duckdb::arrow::array::{Array, AsArray};
use duckdb::arrow::datatypes::DataType;
use std::fmt::Write;

const DAY_MICROS: i64 = 86_400_000_000;

fn whole_days(delta: TimeDelta) -> i64 {
    delta
        .num_microseconds()
        .unwrap_or_default()
        .div_euclid(DAY_MICROS)
}

const FORMULA_PREFIXES: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

/// `YYYY-MM-DD<sep>HH:MM:SS[.ffffff]`.
pub(super) fn iso_text(moment: &NaiveDateTime, separator: char) -> String {
    let mut text = format!("{}{separator}", moment.date());
    write_time(&mut text, moment.time());
    text
}

/// `HH:MM:SS`, then `.ffffff` only when the microseconds are non-zero.
fn write_time(text: &mut String, time: NaiveTime) {
    let _ = write!(text, "{}", time.format("%H:%M:%S"));
    let micros = chrono::Timelike::nanosecond(&time) / 1000;
    if micros != 0 {
        let _ = write!(text, ".{micros:06}");
    }
}

/// Python's `str(timedelta)`, such as `1 day, 2:00:00` or `-1 day, 23:59:59`.
fn write_timedelta(text: &mut String, delta: TimeDelta) {
    let micros = delta.num_microseconds().unwrap_or_default();
    let (days, rest) = (whole_days(delta), micros.rem_euclid(DAY_MICROS));
    if days != 0 {
        let suffix = if days == 1 || days == -1 {
            "day"
        } else {
            "days"
        };
        let _ = write!(text, "{days} {suffix}, ");
    }
    let _ = write!(
        text,
        "{}:{:02}:{:02}",
        rest / 3_600_000_000,
        rest / 60_000_000 % 60,
        rest / 1_000_000 % 60
    );
    if rest % 1_000_000 != 0 {
        let _ = write!(text, ".{:06}", rest % 1_000_000);
    }
}

/// The field Python's `csv` module writes for `csv_value(cell)`; `None` is an empty field.
pub fn csv_text(cell: &ExportCell) -> Option<String> {
    if matches!(cell, ExportCell::Null) {
        return None;
    }
    let mut text = String::new();
    write_value(&mut text, cell);
    Some(text)
}

fn write_value(out: &mut String, cell: &ExportCell) {
    match cell {
        ExportCell::Null => {}
        ExportCell::Bool(flag) => out.push_str(if *flag { "True" } else { "False" }),
        ExportCell::Int(number) => {
            let _ = write!(out, "{number}");
        }
        ExportCell::Float(number) => write_python_float_repr(out, *number),
        ExportCell::Decimal(text) => out.push_str(text),
        ExportCell::Text(text) => {
            if text.starts_with(FORMULA_PREFIXES) {
                out.push('\'');
            }
            out.push_str(text);
        }
        ExportCell::Date(date) => {
            let _ = write!(out, "{date}");
        }
        ExportCell::DateTime(moment) => {
            let _ = write!(out, "{} ", moment.date());
            write_time(out, moment.time());
        }
        ExportCell::Time(time) => write_time(out, *time),
        ExportCell::Duration(delta) => write_timedelta(out, *delta),
    }
}

impl ExportCell {
    /// Appends an Arrow field, borrowing ordinary strings instead of allocating an export cell.
    pub(crate) fn append_csv_array(
        out: &mut String,
        array: &dyn Array,
        row: usize,
        type_name: &str,
        single: bool,
    ) {
        if array.is_null(row) {
            Self::Null.append_csv_field(out, single);
            return;
        }
        if !is_timetz(type_name) {
            let text = match array.data_type() {
                DataType::Utf8 => Some(array.as_string::<i32>().value(row)),
                DataType::LargeUtf8 => Some(array.as_string::<i64>().value(row)),
                DataType::Utf8View => Some(array.as_string_view().value(row)),
                _ => None,
            };
            if let Some(text) = text {
                write_text_field(out, text, single);
                return;
            }
        }
        export_cell(array, row, type_name, &chrono::Local).append_csv_field(out, single);
    }

    /// Appends one quoted CSV field; a lone empty field must be quoted too.
    pub(crate) fn append_csv_field(&self, out: &mut String, single: bool) {
        match self {
            Self::Null if single => out.push_str("\"\""),
            Self::Text(text) => write_text_field(out, text, single),
            Self::Duration(delta) if whole_days(*delta) != 0 => {
                out.push('"');
                write_value(out, self);
                out.push('"');
            }
            _ => write_value(out, self),
        }
    }
}

fn write_text_field(out: &mut String, text: &str, single: bool) {
    let quoted =
        text.contains([',', '"', '\r', '\n']) || (single && text.chars().all(is_illegal_xml));
    if quoted {
        out.push('"');
    }
    // Formula detection is after illegal XML characters have been removed.
    if text
        .chars()
        .find(|c| !is_illegal_xml(*c))
        .is_some_and(|c| FORMULA_PREFIXES.contains(&c))
    {
        out.push('\'');
    }
    if text.contains(is_illegal_xml) {
        for c in text.chars().filter(|c| !is_illegal_xml(*c)) {
            if c == '"' {
                out.push('"');
            }
            out.push(c);
        }
    } else {
        for (position, part) in text.split('"').enumerate() {
            if position > 0 {
                out.push_str("\"\"");
            }
            out.push_str(part);
        }
    }
    if quoted {
        out.push('"');
    }
}

/// Test oracle: one row in the `excel` dialect, ending in `\r\n`.
#[cfg(test)]
pub fn csv_line(fields: &[Option<String>]) -> String {
    if let [only] = fields
        && only.as_deref().is_none_or(str::is_empty)
    {
        return "\"\"\r\n".to_owned();
    }
    let mut line = String::new();
    for (position, field) in fields.iter().enumerate() {
        if position > 0 {
            line.push(',');
        }
        let text = field.as_deref().unwrap_or_default();
        if text.contains([',', '"', '\r', '\n']) {
            line.push('"');
            line.push_str(&text.replace('"', "\"\""));
            line.push('"');
        } else {
            line.push_str(text);
        }
    }
    line.push_str("\r\n");
    line
}
