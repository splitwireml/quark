//! SPL-23 batch 2b (ledger L47): the copies staging makes after calamine are bounded. A sheet is
//! at most 4,096 columns wide (SPL-24 T8, ledger L105 Q2; it was Excel's 16,384 under SEC-18), and
//! the cell text one import stages has a budget (review N1).

use super::super::fixtures::workbook;
use super::budget::saved;
use super::*;

/// Stages `rows` as the sheet data of the fixture workbook, whose shared string 0 is `unused`.
fn stage_rows(rows: &str, mut cell_text: u64) -> Result<Vec<(String, Declared)>> {
    let (_dir, path) = saved(&workbook("xl/", rows, &[]));
    let conn = Connection::open_in_memory().unwrap();
    stage_sheet_within(&conn, &path, "Sheet1", "staged", &mut cell_text, FLUSH_TEXT)
        .map(|(columns, _)| columns)
}

fn assert_too_large(result: Result<Vec<(String, Declared)>>) {
    let error = result.expect_err("the sheet is over its limit");
    assert!(
        error.is::<WorkbookTooLarge>(),
        "unexpected error: {error:#}"
    );
}

/// A first row of two numbers, in `A1` and in `last`.
fn two_cells(last: &str) -> String {
    format!("<row r=\"1\"><c r=\"A1\"><v>1</v></c><c r=\"{last}\"><v>2</v></c></row>")
}

#[test]
fn a_sheet_wider_than_xfd_is_too_large() {
    assert_too_large(stage_rows(&two_cells("XFE1"), CELL_TEXT));
}

/// Staging 16,384 columns costs about 1.6 GB in DuckDB and runs out of memory past 4,096 (SPL-24
/// R7), so the width stops at 4,096 (ledger L105 Q2). A lone cell in `XFD` is one column wide, so
/// column `XFD` itself still stages.
#[test]
fn the_width_stops_at_4096_and_column_xfd_stages() {
    assert_eq!(sheet_width(0, 4_095).unwrap(), 4_096);
    assert_eq!(sheet_width(12_288, 16_383).unwrap(), 4_096);
    assert_eq!(sheet_width(7, 7).unwrap(), 1);
    for (first, last) in [(0, 4_096), (0, 16_383), (0, 16_384)] {
        let error = sheet_width(first, last).expect_err("wider than 4,096 columns");
        assert!(
            error.is::<WorkbookTooLarge>(),
            "unexpected error for {first}..={last}: {error:#}"
        );
    }

    let rows = "<row r=\"1\"><c r=\"XFD1\"><v>1</v></c></row>";
    let columns = stage_rows(rows, CELL_TEXT).expect("XFD is Excel's last column");
    assert_eq!(names(&columns), ["XFD1"]);
}

/// SPL-24 T8 (ledger L105 Q2): a sheet one column past the limit is a 422 that names the limit,
/// and nothing is staged: no stage table is created.
#[test]
fn a_sheet_of_4097_columns_is_a_422_naming_the_limit_before_staging() {
    let (_dir, path) = saved(&workbook("xl/", &two_cells("FAO1"), &[]));
    let conn = Connection::open_in_memory().unwrap();
    let mut left = CELL_TEXT;
    let error = stage_sheet_within(&conn, &path, "Sheet1", "staged", &mut left, FLUSH_TEXT)
        .expect_err("4,097 columns is past the limit");

    let failure = crate::runtime::state::open_failed(&error);
    assert_eq!(
        failure.status(),
        axum::http::StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        failure.detail()
    );
    assert!(failure.detail().contains("4,096"), "{}", failure.detail());
    assert!(failure.detail().contains("column"), "{}", failure.detail());
    let tables: i64 = conn
        .query_row("SELECT count(*) FROM duckdb_tables()", [], |row| row.get(0))
        .unwrap();
    assert_eq!(tables, 0, "the sheet was staged before it was refused");

    let columns = stage_rows(&two_cells("FAN1"), CELL_TEXT).expect("4,096 columns stage");
    assert_eq!(columns.len(), 4_096);
}

/// Seven letters overflow calamine's `u32` column arithmetic: a panic in debug, a wrap in release.
#[test]
fn a_column_reference_past_u32_is_rejected_without_a_panic() {
    assert_too_large(stage_rows(&two_cells("ZZZZZZZ1"), CELL_TEXT));
    let later_row = format!(
        "{}<row r=\"2\"><c r=\"A2\"><v>3</v></c><c r=\"ZZZZZZZ2\"><v>4</v></c></row>",
        two_cells("B1")
    );
    assert_too_large(stage_rows(&later_row, CELL_TEXT));
}

#[test]
fn the_cell_text_budget_matches_the_ledger() {
    assert_eq!(CELL_TEXT, 256 << 20);
}

/// An over-budget sheet is a 422 that says what to do (ledger L54). It still matches
/// `WorkbookTooLarge`, so every other check of that type keeps working.
#[test]
fn an_over_budget_sheet_is_a_422_that_asks_for_csv() {
    let rows = repeated_string(10);
    let total = 4 + 24 * 10;
    let error = stage_rows(&rows, total - 1).expect_err("the sheet is over its limit");
    assert!(error.is::<WorkbookTooLarge>());

    let failure = crate::runtime::state::open_failed(&error);
    assert_eq!(
        failure.status(),
        axum::http::StatusCode::UNPROCESSABLE_ENTITY
    );
    assert!(
        failure.detail().contains("“Sheet1”"),
        "{}",
        failure.detail()
    );
    assert!(failure.detail().contains("256 MiB"), "{}", failure.detail());
    assert!(
        failure.detail().contains("Save it as CSV"),
        "{}",
        failure.detail()
    );
}

/// A numeric first row (so no header) of four `1`s, then `rows` rows of four cells that all
/// reference shared string 0, `unused`: 4 + 24 × `rows` bytes of cell text from a few bytes each.
fn repeated_string(rows: u32) -> String {
    let mut xml = String::from("<row r=\"1\">");
    for column in ["A", "B", "C", "D"] {
        xml += &format!("<c r=\"{column}1\"><v>1</v></c>");
    }
    xml += "</row>";
    for row in 2..=rows + 1 {
        xml += &format!("<row r=\"{row}\">");
        for column in ["A", "B", "C", "D"] {
            xml += &format!("<c r=\"{column}{row}\" t=\"s\"><v>0</v></c>");
        }
        xml += "</row>";
    }
    xml
}

/// Review N1: cells that repeat one shared string count every copy against the budget; a sheet
/// whose cell text fits exactly is staged whole.
#[test]
fn cell_text_past_the_budget_is_too_large_and_an_exact_fit_stages() {
    let rows = repeated_string(10);
    let total = 4 + 24 * 10;

    assert_too_large(stage_rows(&rows, total - 1));
    let columns = stage_rows(&rows, total).expect("the cell text fits the budget exactly");
    assert_eq!(columns.len(), 4);
}

#[test]
fn the_text_budget_counts_utf8_header_bytes_before_cloning() {
    let rows = "<row r=\"1\"><c r=\"A1\" t=\"inlineStr\"><is><t>é</t></is></c></row>";
    assert_too_large(stage_rows(rows, 1));
    assert_eq!(names(&stage_rows(rows, 2).unwrap()), ["é"]);
}

/// Stages the two-cell fixture with `<dimension ref="{reference}"/>` before its sheet data.
fn stage_with_dimension(reference: &str) -> Result<Vec<(String, Declared)>> {
    use super::super::fixtures::SHEET;
    use super::budget::edited;

    let bytes = edited(&workbook("xl/", &two_cells("B1"), &[]), SHEET, |xml| {
        xml.replace(
            "<sheetData>",
            &format!("<dimension ref=\"{reference}\"/><sheetData>"),
        )
    });
    let (_dir, path) = saved(&bytes);
    let conn = Connection::open_in_memory().unwrap();
    stage_sheet(&conn, &path, "Sheet1", "staged", &mut whole_budget())
}

#[test]
fn dimension_columns_are_checked_before_calamine_parses_them() {
    for reference in ["A1:XFE1", "ZZZZZZZ1"] {
        assert_too_large(stage_with_dimension(reference));
    }
}

/// Review P2-1: calamine parses row digits unchecked, so each path is checked before it reads.
#[test]
fn a_cell_row_past_u32_is_rejected_without_a_panic() {
    assert_too_large(stage_rows(&two_cells("B99999999999"), CELL_TEXT));
}

#[test]
fn a_row_element_past_u32_is_rejected_without_a_panic() {
    let rows = "<row r=\"99999999999\"><c><v>1</v></c></row>";
    assert_too_large(stage_rows(rows, CELL_TEXT));
}

#[test]
fn a_dimension_row_past_u32_is_rejected_without_a_panic() {
    assert_too_large(stage_with_dimension("A1:A99999999999"));
}

#[test]
fn a_dimension_ending_before_its_start_is_rejected_without_a_panic() {
    for reference in ["B2:A1", "B1:A2", "A2:B1"] {
        assert_too_large(stage_with_dimension(reference));
    }
    assert_eq!(stage_with_dimension("A1:B1").unwrap().len(), 2);
}

/// `<row r="4294967295">` followed by a row without `r` overflowed calamine's `row_index += 1`.
#[test]
fn a_row_index_at_u32_max_is_rejected_before_the_next_row() {
    let rows = "<row r=\"4294967295\"><c><v>1</v></c></row><row><c><v>2</v></c></row>";
    assert_too_large(stage_rows(rows, CELL_TEXT));
}

/// Recheck N2: quick-xml's lookup stops at the first `r`, while calamine keeps the last, so a
/// duplicate attribute is refused before calamine reads it.
#[test]
fn a_duplicate_cell_reference_is_rejected_without_a_panic() {
    let rows = format!(
        "{}<row r=\"2\"><c r=\"A2\" r=\"A99999999999\"><v>3</v></c></row>",
        two_cells("B1")
    );
    let error = stage_rows(&rows, CELL_TEXT).expect_err("a duplicate attribute is refused");
    assert!(
        format!("{error:#}").contains("duplicated attribute"),
        "unexpected error: {error:#}"
    );
}

#[test]
fn rows_stop_at_excel_s_last_row_and_row_zero_is_rejected() {
    for rows in [
        "<row r=\"1\"><c r=\"A0\"><v>1</v></c></row>",
        "<row r=\"0\"><c><v>1</v></c></row>",
        "<row r=\"1048577\"><c><v>1</v></c></row>",
        "<row r=\"1\"><c r=\"A1048577\"><v>1</v></c></row>",
    ] {
        assert_too_large(stage_rows(rows, CELL_TEXT));
    }
    let rows = "<row r=\"1048576\"><c r=\"A1048576\"><v>1</v></c></row>";
    assert_eq!(names(&stage_rows(rows, CELL_TEXT).unwrap()), ["A1048576"]);
}

/// Review P1-1: the appender keeps rows on its own heap, outside `memory_limit`, until it is
/// flushed, so staging flushes each time `FLUSH_TEXT` bytes of text have been appended.
#[test]
fn staging_flushes_the_appender_each_time_its_text_passes_the_threshold() {
    assert_eq!(FLUSH_TEXT, 64 << 20);
    let (_dir, path) = saved(&workbook("xl/", &repeated_string(10), &[]));
    let conn = Connection::open_in_memory().unwrap();
    // 4 bytes, then 24 a row: the running text reaches 48 after rows 3, 5, 7, 9 and 11.
    let (_, flushes) =
        stage_sheet_within(&conn, &path, "Sheet1", "small", &mut whole_budget(), 48).unwrap();
    assert_eq!(flushes, 5);
    let (_, flushes) =
        stage_sheet_within(&conn, &path, "Sheet1", "large", &mut whole_budget(), 245).unwrap();
    assert_eq!(flushes, 0);
    let count = |table: &str| -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert_eq!((count("small"), count("large")), (11, 11));
}
