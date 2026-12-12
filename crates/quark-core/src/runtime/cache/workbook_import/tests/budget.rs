//! Ledger L55: one cell-text budget for every sheet of an import.

use super::*;

/// Ledger L55 (recheck N1): the cell-text budget is for the whole import, not reset per sheet,
/// and the 422 names the sheet that crossed it.
#[test]
fn the_cell_text_budget_spans_every_sheet_of_one_import() {
    let dir = tempfile::tempdir().unwrap();
    let mut workbook = Workbook::new();
    for name in ["One", "Two"] {
        let sheet = workbook.add_worksheet();
        sheet.set_name(name).unwrap();
        strings(sheet, 0, &["head", "text"]);
    }
    let file = dir.path().join("book.xlsx");
    workbook.save(&file).unwrap();
    let cache = dir.path().join("cache");
    fs::create_dir_all(&cache).unwrap();
    let names = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.to_owned()).collect() };

    // Each sheet stages 8 bytes, so either fits a 12-byte budget alone.
    for sheet in ["One", "Two"] {
        let partial = cache.join(format!("{sheet}.duckdb"));
        build(&file, &names(&[sheet]), &cache, &partial, 12).unwrap();
    }
    let error = build(
        &file,
        &names(&["One", "Two"]),
        &cache,
        &cache.join("both.duckdb"),
        12,
    )
    .expect_err("the two sheets together pass the budget");

    let failure = crate::runtime::state::open_failed(&error);
    assert_eq!(
        failure.status(),
        axum::http::StatusCode::UNPROCESSABLE_ENTITY
    );
    assert!(failure.detail().contains("“Two”"), "{}", failure.detail());
    assert!(
        failure.detail().contains("Save it as CSV"),
        "{}",
        failure.detail()
    );
}
