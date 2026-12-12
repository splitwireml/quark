//! SPL-24 T10 (plan R8, N5, ledger L105 Q3): a workbook node reads its sheets from its typed
//! cache, attached READ_ONLY, instead of copying every sheet into memory. The cache file joins
//! the node's SEC-5 allowlist, so these tests pin what that one allowed file must not open up,
//! with `cache_seal`'s attack list. A workspace already attaches the same cache under the same
//! allowlist, so the workspace runs the same checks today.

use super::cache_seal::{assert_cache_untouched, attached, cache_alias, cache_breaches, rows_of};
use super::lockdown::{node_record, two_uploads, workbook_upload};
use super::*;
use crate::runtime::cache::workbook_import::workbook_key;
use crate::runtime::registry::ProjectRecord;
use std::path::PathBuf;

/// The cache file a workbook node over `sheets` of `book` reads.
fn cache_of(book: &Path, sheets: &[&str], dirs: &Dirs) -> PathBuf {
    let sheets: Vec<String> = sheets.iter().map(|&sheet| sheet.to_owned()).collect();
    workbook_key(book, &sheets).unwrap().final_path(&dirs.cache)
}

fn workbook_cache_key(book: &Path, sheets: &[&str]) -> ColumnarKey {
    let sheets: Vec<String> = sheets.iter().map(|&sheet| sheet.to_owned()).collect();
    workbook_key(book, &sheets).unwrap()
}

fn sheet_rows(conn: &Connection, sheet: &str) -> i64 {
    conn.query_row(
        &format!("SELECT count(*) FROM main.{}", quote_ident(sheet)),
        [],
        |row| row.get(0),
    )
    .unwrap()
}

/// Red until T10: the node holds no sheet tables in memory; it reads the attached cache.
#[test]
#[ignore = "SPL-24 T10: red until workbook nodes attach their cache"]
fn workbook_node_reads_its_sheets_from_the_attached_cache() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    fs::create_dir_all(dirs.uploads()).unwrap();
    let book = workbook_upload(&dirs);
    let cache = cache_of(&book, &["Sales"], &dirs);

    let engine = Engine::open_node(&node_record("w1", &book, Some(&["Sales"])), &dirs).unwrap();

    let guard = engine.primary();
    assert_eq!(sheet_rows(&guard.conn, "Sales"), 2);
    let tables: i64 = guard
        .conn
        .query_row(
            "SELECT count(*) FROM duckdb_tables() WHERE database_name = current_database()",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0, "the node copied its sheets into memory");
    let path = cache.to_string_lossy().into_owned();
    let databases = attached(&guard.conn);
    assert!(
        databases
            .iter()
            .any(
                |(_, attached_path, readonly)| attached_path.as_deref() == Some(&*path)
                    && *readonly
            ),
        "the cache is not attached read-only: {databases:?}"
    );
    assert_eq!(
        databases.len(),
        1,
        "only the cache is attached: {databases:?}"
    );
}

/// SEC-5 with the cache attached: the node may read that one file and nothing else, and may
/// never write it. Green today (nothing is attached); must stay green after T10.
#[test]
fn workbook_node_cannot_write_its_cache_or_reach_another_file() {
    let root = tempfile::tempdir().unwrap();
    // Canonical, as the app's own folders are: DuckDB checks the resolved path.
    let dirs = dirs_in(&fs::canonicalize(root.path()).unwrap());
    let (first, second) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);
    let other_book = dirs.uploads().join("other.xlsx");
    fs::copy(&book, &other_book).unwrap();
    // Another node's cache in the same folder: a different workbook, and the same one with
    // other sheets would share the folder the same way.
    let _other =
        Engine::open_node(&node_record("w2", &other_book, Some(&["Sales"])), &dirs).unwrap();
    let other_cache = cache_of(&other_book, &["Sales"], &dirs);
    assert!(other_cache.is_file());
    let cache = cache_of(&book, &["Sales"], &dirs);
    let record = node_record("w1", &book, Some(&["Sales"]));

    let engine = Engine::open_node(&record, &dirs).unwrap();

    let before = fs::read(&cache).unwrap();
    let guard = engine.primary();
    let original = rows_of(&guard.conn, "main.\"Sales\"");
    let own = cache_alias(&guard.conn, &cache, &workbook_cache_key(&book, &["Sales"]));
    let breaches = cache_breaches(
        &guard.conn,
        &cache,
        &own,
        "Sales",
        &[&first, &second, &book, &other_book, &other_cache],
    );
    drop(guard);
    drop(engine);
    assert_cache_untouched(breaches, &cache, &before, &original, || {
        let fresh = Engine::open_node(&record, &dirs).unwrap();
        rows_of(&fresh.primary().conn, "main.\"Sales\"")
    });
}

/// The same checks on a workspace, which today attaches the cache READ_ONLY after lockdown,
/// with the cache and its log in `allowed_paths`: the shape T10 gives a node.
/// Red until T10a (ledger L120).
#[test]
fn workspace_cannot_write_an_attached_workbook_cache() {
    let root = tempfile::tempdir().unwrap();
    // Canonical, as the app's own folders are: DuckDB checks the resolved path.
    let dirs = dirs_in(&fs::canonicalize(root.path()).unwrap());
    let (first, second) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);
    let cache = cache_of(&book, &["Sales"], &dirs);
    let project = ProjectRecord {
        id: "p1".to_owned(),
        name: "P1".to_owned(),
        node_id: "n1".to_owned(),
    };
    let mut record = node_record("w1", &book, Some(&["Sales"]));
    record.project_id = Some("p1".to_owned());

    let engine = Engine::open_workspace(&project, std::slice::from_ref(&record), &dirs).unwrap();
    engine.mount(&project, &record).unwrap();

    let before = fs::read(&cache).unwrap();
    let guard = engine.primary();
    let own = cache_alias(&guard.conn, &cache, &workbook_cache_key(&book, &["Sales"]));
    assert!(
        attached(&guard.conn)
            .iter()
            .any(|(_, _, readonly)| *readonly),
        "the workspace attaches the cache: {:?}",
        attached(&guard.conn)
    );
    let original = rows_of(&guard.conn, &format!("{own}.main.\"Sales\""));
    // A workspace may read its sources' own files, the workbook among them.
    let breaches = cache_breaches(&guard.conn, &cache, &own, "Sales", &[&first, &second]);
    drop(guard);
    drop(engine);
    assert_cache_untouched(breaches, &cache, &before, &original, || {
        let fresh = Engine::open_node(&node_record("w2", &book, Some(&["Sales"])), &dirs).unwrap();
        rows_of(&fresh.primary().conn, "main.\"Sales\"")
    });
}

/// Two nodes on one key share the cache file read-only: both read it at once, and dropping one
/// leaves the other reading.
#[test]
fn two_workbook_nodes_on_one_key_read_one_cache() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    fs::create_dir_all(dirs.uploads()).unwrap();
    let book = workbook_upload(&dirs);
    let record = node_record("w1", &book, Some(&["Sales"]));

    let first = Engine::open_node(&record, &dirs).unwrap();
    let second = Engine::open_node(&node_record("w2", &book, Some(&["Sales"])), &dirs).unwrap();

    assert_eq!(sheet_rows(&first.primary().conn, "Sales"), 2);
    assert_eq!(sheet_rows(&second.primary().conn, "Sales"), 2);
    drop(first);
    assert_eq!(sheet_rows(&second.primary().conn, "Sales"), 2);
    let reopened = Engine::open_node(&record, &dirs).unwrap();
    assert_eq!(sheet_rows(&reopened.primary().conn, "Sales"), 2);
}
