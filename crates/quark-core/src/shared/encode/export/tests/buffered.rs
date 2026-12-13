//! Buffered CSV fields retain the existing text and quoting contract.

use super::*;

#[test]
fn csv_buffered_fields_match_existing_lines() {
    let date = NaiveDate::from_ymd_opt(2024, 1, 5).unwrap();
    let cells = [
        ExportCell::Null,
        text(""),
        text("a,\"b\"\r\n世界"),
        text("-formula"),
        text("plain"),
        text("\r"),
        text("\n"),
        text("\""),
        text("\0="),
        ExportCell::Int(-42),
        ExportCell::Float(-0.0),
        ExportCell::Float(1e16),
        ExportCell::Decimal("-1.50".to_owned()),
        ExportCell::Date(date),
        ExportCell::DateTime(date.and_hms_micro_opt(1, 2, 3, 5).unwrap()),
        ExportCell::Time(NaiveTime::from_hms_micro_opt(1, 2, 3, 5).unwrap()),
        ExportCell::Duration(TimeDelta::microseconds(-1)),
        ExportCell::Duration(TimeDelta::hours(2)),
    ];
    let mut buffer = String::with_capacity(1024);
    for cell in &cells {
        buffer.clear();
        cell.append_csv_field(&mut buffer, true);
        buffer.push_str("\r\n");
        assert_eq!(buffer, csv_line(&[oracle_text(cell)]));
    }
    buffer.clear();
    for (position, cell) in cells.iter().enumerate() {
        if position > 0 {
            buffer.push(',');
        }
        cell.append_csv_field(&mut buffer, false);
    }
    buffer.push_str("\r\n");
    assert_eq!(
        buffer,
        csv_line(&cells.iter().map(oracle_text).collect::<Vec<_>>())
    );
}

// Export cells normally reach the old encoder after illegal XML characters are stripped.
fn oracle_text(cell: &ExportCell) -> Option<String> {
    match cell {
        ExportCell::Text(value) => csv_text(&text(
            &value
                .chars()
                .filter(|c| !is_illegal_xml(*c))
                .collect::<String>(),
        )),
        _ => csv_text(cell),
    }
}

#[test]
fn csv_buffered_formula_prefix_follows_illegal_character_stripping() {
    for (raw, expected) in [
        ("\0=1+1", "'=1+1"),
        ("\u{7}-x", "'-x"),
        ("\u{fffe}@x", "'@x"),
    ] {
        for single in [false, true] {
            let mut buffer = String::new();
            text(raw).append_csv_field(&mut buffer, single);
            assert_eq!(buffer, expected, "raw={raw:?}, single={single}");
        }
    }
}
