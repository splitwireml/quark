//! Workbook fixtures, oversized-node validation and workbook cache deletes for source lifecycle tests.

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

#[test]
fn deleting_a_workbook_node_removes_its_cache_file() {
    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[]);
    let book = workbook_file(root.path(), "book");
    confirm_workbook(&state, "w", &book, &["S1", "S2"], None);
    let cache = workbook_cache(&state, &book, &["S1", "S2"]);
    assert!(cache.is_file(), "confirming a workbook builds its cache");

    state.delete_source("default", "w").unwrap();

    assert!(!cache.exists(), "the workbook cache outlived its only node");
    assert!(cache_files(&state.0.dirs).is_empty());
    assert!(book.exists(), "only uploads lose their file");
}

#[test]
fn workbook_cache_shared_by_two_nodes_goes_with_the_second() {
    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[]);
    let book = workbook_file(root.path(), "book");
    confirm_workbook(&state, "w1", &book, &["S1"], None);
    confirm_workbook(&state, "w2", &book, &["S1"], None);
    let cache = workbook_cache(&state, &book, &["S1"]);
    assert_eq!(
        cache_files(&state.0.dirs),
        std::slice::from_ref(&cache),
        "one key, one file"
    );

    state.delete_source("default", "w1").unwrap();

    assert!(
        cache.is_file(),
        "the cache went while another node still uses it"
    );
    assert_eq!(sheet_rows(&state, "w2", "S1"), 3);
    state.catalog().engines.remove("w2");
    assert_eq!(sheet_rows(&state, "w2", "S1"), 3, "reopening the node");

    state.delete_source("default", "w2").unwrap();

    assert!(
        !cache.exists(),
        "the cache outlived the last node on its key"
    );
}

#[test]
fn deleting_other_nodes_leaves_workbook_caches_alone() {
    let root = tempfile::tempdir().unwrap();
    let csv = entry(root.path(), "c", None);
    let db_file = root.path().join("d.duckdb");
    duckdb::Connection::open(&db_file)
        .unwrap()
        .execute_batch("CREATE TABLE t AS SELECT 1 AS x")
        .unwrap();
    let db = json!({"id": "d", "name": "D", "kind": "duckdb", "source": db_file.to_string_lossy()});
    let state = started(root.path(), &[csv, db], &[]);
    let kept_book = workbook_file(root.path(), "kept");
    let gone_book = workbook_file(root.path(), "gone");
    confirm_workbook(&state, "kept", &kept_book, &["S1", "S2"], None);
    confirm_workbook(&state, "other_sheets", &gone_book, &["S2"], None);
    confirm_workbook(&state, "gone", &gone_book, &["S1"], None);
    let kept = workbook_cache(&state, &kept_book, &["S1", "S2"]);
    let other_sheets = workbook_cache(&state, &gone_book, &["S2"]);
    let gone = workbook_cache(&state, &gone_book, &["S1"]);

    state.delete_source("default", "c").unwrap();
    state.delete_source("default", "d").unwrap();
    assert_eq!(
        cache_files(&state.0.dirs).len(),
        3,
        "a CSV or database delete took a workbook cache"
    );

    state.delete_source("default", "gone").unwrap();

    assert!(!gone.exists(), "the deleted node's cache stayed");
    assert!(kept.is_file(), "another workbook's cache went");
    assert!(
        other_sheets.is_file(),
        "the same workbook's cache for other sheets went"
    );
    assert_eq!(sheet_rows(&state, "kept", "S2"), 1);
}

/// A workbook node in a project is mounted by the workspace engine, which attaches its cache
/// file. Deleting the node while a request still holds that engine succeeds; on Unix the file
/// is unlinked at once and the open handle keeps working until the engine drops. (On Windows
/// `remove_with_retry` would leave it for eviction, so the file check is Unix-only.)
#[test]
fn deleting_a_workbook_node_whose_cache_is_open_elsewhere() {
    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[project("p")]);
    let book = workbook_file(root.path(), "book");
    confirm_workbook(&state, "w", &book, &["S1"], Some("p"));
    #[cfg(unix)]
    let cache = workbook_cache(&state, &book, &["S1"]);
    let views = project_views(&state, "p").unwrap();
    assert!(!views.is_empty(), "the workspace mounts the workbook");
    let held = state.engine_for_node("project_p").unwrap();

    state.delete_source("p", "w").unwrap();

    #[cfg(unix)]
    assert!(!cache.exists(), "the cache outlived its only node");
    let attached: i64 = held
        .primary()
        .conn
        .query_row(
            "SELECT count(*) FROM duckdb_databases() WHERE NOT internal",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(attached > 0, "the held engine still answers");
    drop(held);
    assert!(state.catalog().sources_of("p").next().is_none());
}

/// SPL-24 T10: a default-project workbook node reads its cache attached READ_ONLY, so deleting
/// the node while a request still holds its engine must work as T7's does for a workspace: on
/// Unix the file is unlinked at once, the held engine keeps reading until it drops, and a new
/// node over the same workbook imports a fresh cache at the same path.
#[test]
fn deleting_a_workbook_node_while_its_own_engine_holds_the_cache() {
    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[]);
    let book = workbook_file(root.path(), "book");
    confirm_workbook(&state, "w", &book, &["S1"], None);
    let cache = workbook_cache(&state, &book, &["S1"]);
    assert!(cache.is_file());
    let held = state.engine_for_node("w").unwrap();

    state.delete_source("default", "w").unwrap();

    #[cfg(unix)]
    assert!(!cache.exists(), "the cache outlived its only node");
    let rows: i64 = held
        .primary()
        .conn
        .query_row("SELECT count(*) FROM main.\"S1\"", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 3, "the held engine still answers");
    assert!(state.catalog().sources_of("default").next().is_none());

    confirm_workbook(&state, "again", &book, &["S1"], None);
    assert!(cache.is_file(), "the new node imported a fresh cache");
    assert_eq!(sheet_rows(&state, "again", "S1"), 3);
    drop(held);
    assert_eq!(
        sheet_rows(&state, "again", "S1"),
        3,
        "the old engine's drop"
    );
    state.catalog().engines.remove("again");
    assert_eq!(sheet_rows(&state, "again", "S1"), 3, "reopening the node");
}
