//! SPL-24 T5 (plan R6, R7): `measure` runs in two phases, at most 16 columns per batch.
// Phase 1 measures every column's filled count, numeric ratio and fractions; phase 2 runs the DATE
// and TIMESTAMP `TRY_CAST`s (the slow ones: a failed cast formats an error) only for columns below
// 0.9 numeric and not declared as dates. The type guards hold today and must keep holding; the
// route checks read the SQL `measure` sends from DuckDB's QueryLog.

use super::*;
use crate::runtime::cache::workbook::stage_sheet;

const ROWS: u32 = 100;

/// One sheet with every kind of column `column_expression` tells apart, `ROWS` data rows each.
fn kinds_sheet(dir: &Path) -> PathBuf {
    let day = Format::new().set_num_format("yyyy-mm-dd");
    let date = ExcelDateTime::parse_from_str("2024-01-02").unwrap();
    save(dir, |sheet| {
        let headers = [
            "numeric",
            "integer",
            "fraction",
            "date_text",
            "timestamp_text",
            "declared_date",
            "declared_mixed",
            "mixed",
            "text",
        ];
        for (column, header) in (0u16..).zip(headers) {
            sheet.write_string(0, column, header).unwrap();
        }
        for r in 0..ROWS {
            let at = r + 1;
            let day_of_month = r % 28 + 1;
            sheet.write_number(at, 0, f64::from(r) + 0.5).unwrap();
            sheet.write_number(at, 1, f64::from(r + 1)).unwrap();
            sheet.write_string(at, 2, format!("{r}.25")).unwrap();
            sheet
                .write_string(at, 3, format!("2024-01-{day_of_month:02}"))
                .unwrap();
            sheet
                .write_string(at, 4, format!("2024-01-{day_of_month:02} 12:30:00"))
                .unwrap();
            sheet
                .write_datetime_with_format(at, 5, &date, &day)
                .unwrap();
            if r == 0 {
                sheet
                    .write_datetime_with_format(at, 6, &date, &day)
                    .unwrap();
            } else {
                sheet.write_string(at, 6, "later").unwrap();
            }
            let mixed = if r < 85 {
                format!("{}", r + 1)
            } else {
                format!("x{r}")
            };
            sheet.write_string(at, 7, mixed).unwrap();
            sheet.write_string(at, 8, format!("word{r}")).unwrap();
        }
    })
}

/// 200 columns `c000`..`c199`, crossing batch boundaries at 16 and at 64. By `column % 4`: a
/// number, a word, a date text and a timestamp text, each encoding its column number.
fn wide_sheet(dir: &Path) -> PathBuf {
    save(dir, |sheet| {
        for column in 0u16..200 {
            sheet
                .write_string(0, column, format!("c{column:03}"))
                .unwrap();
            for row in 1u32..=3 {
                let day = column % 28 + 1;
                match column % 4 {
                    0 => sheet
                        .write_number(row, column, f64::from(column) + f64::from(row) / 4.0)
                        .map(|_| ()),
                    1 => sheet
                        .write_string(row, column, format!("w{column}-{row}"))
                        .map(|_| ()),
                    2 => sheet
                        .write_string(row, column, format!("2024-02-{day:02}"))
                        .map(|_| ()),
                    _ => sheet
                        .write_string(
                            row,
                            column,
                            format!("2024-02-{day:02} {:02}:15:00", column % 24),
                        )
                        .map(|_| ()),
                }
                .unwrap();
            }
        }
    })
}

/// What one wide column must become: its type and its first cell.
fn wide_expected(column: u16) -> (String, String) {
    let day = column % 28 + 1;
    let (kind, value) = match column % 4 {
        0 => ("DOUBLE", format!("{}", f64::from(column) + 0.25)),
        1 => ("VARCHAR", format!("w{column}-1")),
        2 => ("DATE", format!("2024-02-{day:02}")),
        _ => (
            "TIMESTAMP",
            format!("2024-02-{day:02} {:02}:15:00", column % 24),
        ),
    };
    (kind.to_owned(), value)
}

/// Stages `Sheet` of `file` on a fresh connection that logs every query, runs `measure` on it and
/// returns the measures and every SQL statement `measure` sent.
fn logged_measure(file: &Path) -> (Vec<(String, Declared)>, Vec<Ratios>, Vec<String>) {
    let conn = Connection::open_in_memory().unwrap();
    let mut text_left = CELL_TEXT;
    let columns = stage_sheet(&conn, file, "Sheet", STAGE, &mut text_left).unwrap();
    conn.execute_batch("CALL enable_logging('QueryLog')")
        .unwrap();
    let ratios = measure(&conn, &columns).unwrap();
    conn.execute_batch("CALL disable_logging()").unwrap();
    let mut statement = conn
        .prepare("SELECT message FROM duckdb_logs WHERE type = 'QueryLog'")
        .unwrap();
    let sent = statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .filter(|sql| sql.contains(STAGE))
        .collect();
    (columns, ratios, sent)
}

/// Whether any statement casts `column` to `kind` (DATE or TIMESTAMP).
fn casts(sent: &[String], column: &str, kind: &str) -> bool {
    let needle = format!("{} AS {kind})", quote_ident(column)).to_uppercase();
    sent.iter().any(|sql| sql.to_uppercase().contains(&needle))
}

#[test]
fn two_phase_measure_keeps_every_kinds_type_and_values() {
    let dir = tempfile::tempdir().unwrap();
    let file = kinds_sheet(dir.path());

    let cached = import_workbook(&file, &sheets(), &dir.path().join("cache")).unwrap();

    let conn = open_cache(&cached);
    let found = |column: &str, row: usize| {
        (
            column_type(&conn, "Sheet", column),
            cell(&conn, "Sheet", column, row),
        )
    };
    let text = |kind: &str, value: &str| (kind.to_owned(), value.to_owned());
    assert_eq!(found("numeric", 0), text("DOUBLE", "0.5"));
    assert_eq!(found("numeric", 99), text("DOUBLE", "99.5"));
    assert_eq!(found("integer", 0), text("DOUBLE", "1.0"));
    assert_eq!(found("fraction", 3), text("DOUBLE", "3.25"));
    assert_eq!(found("date_text", 0), text("DATE", "2024-01-01"));
    assert_eq!(found("date_text", 29), text("DATE", "2024-01-02"));
    assert_eq!(
        found("timestamp_text", 1),
        text("TIMESTAMP", "2024-01-02 12:30:00")
    );
    assert_eq!(found("declared_date", 0), text("DATE", "2024-01-02"));
    assert_eq!(found("declared_mixed", 0), text("DATE", "2024-01-02"));
    assert_eq!(found("mixed", 0), text("VARCHAR", "1"));
    assert_eq!(found("mixed", 99), text("VARCHAR", "x99"));
    assert_eq!(found("text", 2), text("VARCHAR", "word2"));
    // Python's rule casts the declared column's texts to NULL; it stays a DATE column.
    let later: Option<String> = conn
        .query_row(
            "SELECT CAST(declared_mixed AS VARCHAR) FROM \"Sheet\" OFFSET 1 LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(later, None);
}

#[test]
fn two_phase_measure_keeps_types_and_values_across_16_and_64_column_batches() {
    let dir = tempfile::tempdir().unwrap();
    let file = wide_sheet(dir.path());

    let cached = import_workbook(&file, &sheets(), &dir.path().join("cache")).unwrap();

    let conn = open_cache(&cached);
    for column in 0u16..200 {
        let name = format!("c{column:03}");
        let found = (
            column_type(&conn, "Sheet", &name),
            cell(&conn, "Sheet", &name, 0),
        );
        assert_eq!(found, wide_expected(column), "{name}");
    }
}

#[test]
fn date_and_timestamp_casts_run_only_for_columns_below_numeric_share_and_not_declared_dates() {
    let dir = tempfile::tempdir().unwrap();
    let file = kinds_sheet(dir.path());

    let (columns, _, sent) = logged_measure(&file);

    assert!(!sent.is_empty(), "the QueryLog caught no measure query");
    let declared: Vec<_> = columns
        .iter()
        .filter(|(_, declared)| *declared == Declared::Date)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(declared, ["declared_date", "declared_mixed"]);
    for skipped in [
        "numeric",
        "integer",
        "fraction",
        "declared_date",
        "declared_mixed",
    ] {
        for kind in ["DATE", "TIMESTAMP"] {
            assert!(!casts(&sent, skipped, kind), "{skipped} was cast to {kind}");
        }
    }
    for measured in ["date_text", "timestamp_text", "mixed", "text"] {
        for kind in ["DATE", "TIMESTAMP"] {
            assert!(
                casts(&sent, measured, kind),
                "{measured} not cast to {kind}"
            );
        }
    }
}

#[test]
fn measure_batches_hold_at_most_16_columns() {
    let dir = tempfile::tempdir().unwrap();
    let file = wide_sheet(dir.path());

    let (columns, ratios, sent) = logged_measure(&file);

    assert_eq!((columns.len(), ratios.len()), (200, 200));
    let mut measured = std::collections::BTreeSet::new();
    for sql in &sent {
        let named: std::collections::BTreeSet<_> = (0..200)
            .map(|column| format!("c{column:03}"))
            .filter(|name| sql.contains(&quote_ident(name)))
            .collect();
        assert!(
            named.len() <= 16,
            "a measure query holds {} columns",
            named.len()
        );
        measured.extend(named);
    }
    assert_eq!(measured.len(), 200);
    // Phase 2 still measures the right columns: numbers stay numbers, dates stay dates.
    for (at, ratio) in ratios.iter().enumerate() {
        let column = u16::try_from(at).unwrap();
        let (kind, _) = wide_expected(column);
        let numeric = ratio.numeric.is_some_and(|share| share >= CAST_SHARE);
        assert_eq!(numeric, kind == "DOUBLE", "c{column:03}");
        if kind == "DATE" {
            assert_eq!(ratio.date, Some(1.0), "c{column:03}");
        }
        if kind == "TIMESTAMP" {
            assert!(ratio.has_time, "c{column:03}");
            assert_eq!(ratio.timestamp, Some(1.0), "c{column:03}");
        }
    }
}
