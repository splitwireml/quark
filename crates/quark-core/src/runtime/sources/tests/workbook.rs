//! Workbook fixtures and oversized-node validation for source lifecycle tests.

use super::*;

/// Review P2-c: a workbook that fails the inflation check when its node opens answers 422,
/// as it does at upload, not the 400 for an unreadable file.
#[test]
fn opening_an_oversized_workbook_node_is_422() {
    use crate::runtime::cache::workbook::fixtures::{ROWS, workbook};
    use crate::runtime::registry::SourceRecord;

    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[]);
    let book = root.path().join("big.xlsx");
    let cell = "A".repeat(2 << 20);
    let rows =
        format!("{ROWS}<row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>{cell}</t></is></c></row>");
    std::fs::write(&book, workbook("xl/", &rows, &[])).unwrap();
    let raw = json!({"id": "w", "name": "W", "kind": "xlsx", "source": book.to_string_lossy()});
    let source = SourceRecord::from_raw(raw.as_object().unwrap()).unwrap();

    assert_eq!(
        failure(state.open_node_engine(&source)),
        (422, "Workbook is too large to open".to_owned())
    );
}

// SPL-24 T7 (plan R8, N6): a workbook node's typed cache file goes with the last node on its key.

/// A workbook with sheets `S1` (three rows) and `S2` (one row), named after `stem`.
pub(super) fn workbook_file(root: &std::path::Path, stem: &str) -> PathBuf {
    let path = root.join(format!("{stem}.xlsx"));
    let mut book = rust_xlsxwriter::Workbook::new();
    let first = book.add_worksheet();
    first.set_name("S1").unwrap();
    first.write_string(0, 0, "a").unwrap();
    for row in 1..=3 {
        first.write_number(row, 0, f64::from(row)).unwrap();
    }
    let second = book.add_worksheet();
    second.set_name("S2").unwrap();
    second.write_string(0, 0, "b").unwrap();
    second.write_string(1, 0, "x").unwrap();
    book.save(&path).unwrap();
    path
}

/// Confirms a workbook node over `sheets` of `book` into `project` (the default when `None`).
pub(super) fn confirm_workbook(
    state: &crate::runtime::AppState,
    id: &str,
    book: &std::path::Path,
    sheets: &[&str],
    project: Option<&str>,
) -> crate::runtime::registry::SourceRecord {
    let mut raw = json!({
        "id": id, "name": id.to_uppercase(), "kind": "xlsx",
        "source": book.to_string_lossy(), "sheets": sheets,
    });
    if let Some(project) = project {
        raw["project_id"] = json!(project);
    }
    let source =
        crate::runtime::registry::SourceRecord::from_raw(raw.as_object().unwrap()).unwrap();
    register(state, source.clone()).unwrap();
    source
}

/// The cache file a workbook node over `sheets` of `book` reads.
pub(super) fn workbook_cache(
    state: &crate::runtime::AppState,
    book: &std::path::Path,
    sheets: &[&str],
) -> PathBuf {
    let sheets: Vec<String> = sheets.iter().map(|&sheet| sheet.to_owned()).collect();
    crate::runtime::cache::workbook_import::workbook_key(book, &sheets)
        .unwrap()
        .final_path(&state.0.dirs.cache)
}

pub(super) fn sheet_rows(state: &crate::runtime::AppState, node_id: &str, sheet: &str) -> i64 {
    let engine = state.engine_for_node(node_id).unwrap();
    let primary = engine.primary();
    primary
        .conn
        .query_row(
            &format!(
                "SELECT count(*) FROM main.{}",
                crate::shared::sql::quote_ident(sheet)
            ),
            [],
            |row| row.get(0),
        )
        .unwrap()
}
