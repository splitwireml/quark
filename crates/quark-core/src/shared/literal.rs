//! SQL literal rendering that matches the Python backend.

use serde_json::Value;

use crate::shared::sql::sql_string;

/// Formats `x` the way Python's `repr(float)` does.
pub fn python_float_repr(x: f64) -> String {
    let mut text = String::with_capacity(24);
    write_python_float_repr(&mut text, x);
    text
}

/// Appends Python's float representation without allocating a temporary string.
pub(crate) fn write_python_float_repr(text: &mut String, x: f64) {
    use std::fmt::Write;

    let magnitude = x.abs();
    if x.is_finite() && (magnitude >= 1e16 || (magnitude != 0.0 && magnitude < 1e-4)) {
        let _ = write!(text, "{x:e}");
        let Some(exponent_at) = text.rfind('e') else {
            return;
        };
        let Ok(exponent) = text[exponent_at + 1..].parse::<i32>() else {
            return;
        };
        text.truncate(exponent_at + 1);
        let sign = if exponent < 0 { '-' } else { '+' };
        let _ = write!(text, "{sign}{:02}", exponent.unsigned_abs());
    } else {
        let _ = write!(text, "{x}");
        if x.is_finite() && x.fract() == 0.0 {
            text.push_str(".0");
        }
    }
}

/// Renders a JSON value as a SQL literal.
pub fn literal(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_owned(),
        Value::Bool(true) => "TRUE".to_owned(),
        Value::Bool(false) => "FALSE".to_owned(),
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() => python_float_repr(float),
            _ => number.to_string(),
        },
        Value::String(text) => sql_string(text),
        Value::Array(_) | Value::Object(_) => sql_string(&value.to_string()),
    }
}
#[cfg(test)]
mod tests;
