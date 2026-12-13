//! SPL-24 T10b: no engine may rewrite an upload, and R-1's same-key re-mount after eviction.
// Ledger L123, PRE-2: an engine that lists an upload on its SEC-5 allowlist may never rewrite
// it. DuckDB's allowlist grants writes too, and `COPY … (USE_TMP_FILE false)` truncates a listed
// file in place, so a flat node, a workspace or a join could plant rows that every later engine,
// and the next import, reads. Each test arrives its uploads through
// `register_upload`, as both upload routes do, attacks them through the engines the app opens,
// then checks the bytes, a fresh engine and a re-import.

use crate::features::sources::uploads::register_upload;
use crate::relation::describe::DatasetInfo;
use crate::runtime::AppState;
use crate::runtime::cache::columnar_key::ColumnarKey;
use crate::runtime::engine::Engine;
use crate::runtime::engine::tests::cache_seal::{attached, import_flat, rows_of};
use crate::runtime::files::remove_cache_files;
use crate::runtime::mount::import_job;
use crate::runtime::registry::{ProjectRecord, SourceRecord};
use crate::runtime::state::fixtures::*;
use crate::shared::ids::dataset_id;
use crate::shared::sql::{quote_ident, sql_string};
use duckdb::Connection;
use std::fs;
use std::path::{Path, PathBuf};

/// A canonical root, as the app's own folders are: DuckDB checks the resolved path.
pub(super) fn canonical_root() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    (temp, root)
}

/// Writes `bytes` as upload `id` and registers it, as the upload routes do.
pub(super) fn arrive(
    state: &AppState,
    project: Option<&str>,
    id: &str,
    name: &str,
    bytes: &[u8],
) -> PathBuf {
    let ext = &name[name.rfind('.').unwrap()..];
    let path = state.upload_path(id, ext);
    fs::write(&path, bytes).unwrap();
    register_upload(state, project, id, name, &path).unwrap();
    path
}

pub(super) fn workbook_bytes(root: &Path) -> Vec<u8> {
    let path = root.join("scratch.xlsx");
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Sales").unwrap();
    sheet.write_string(0, 0, "a").unwrap();
    sheet.write_number(1, 0, 1.0).unwrap();
    sheet.write_number(2, 0, 2.0).unwrap();
    book.save(&path).unwrap();
    let bytes = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    bytes
}

pub(super) fn database_bytes(root: &Path) -> Vec<u8> {
    let path = root.join("scratch.duckdb");
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE items AS SELECT * FROM (VALUES (1), (2)) t(a)")
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    bytes
}

/// Registers the staged workbook `id` over its `Sales` sheet, as confirming it does.
pub(super) fn confirm_sheets(state: &AppState, id: &str, book: &Path, project: &str) {
    let source = SourceRecord {
        id: id.to_owned(),
        name: "book.xlsx".to_owned(),
        kind: "upload".to_owned(),
        source: book.to_path_buf(),
        project_id: Some(project.to_owned()),
        dataset_name: None,
        sheets: Some(vec!["Sales".to_owned()]),
    };
    let engine = state.open_node_engine(&source).unwrap();
    let record = source.to_raw();
    state.register_source(source, record, engine).unwrap();
}

pub(super) fn source(state: &AppState, id: &str) -> SourceRecord {
    let catalog = state.catalog();
    catalog.sources.iter().find(|s| s.id == id).unwrap().clone()
}

/// Every write through `conn` that reached `upload` or a log beside it, each tried on its own.
/// A plain ATTACH is not counted when it succeeds: DuckDB attaches a non-database path as an
/// empty catalog that never touches the file. `check_upload` judges it by the bytes.
pub(super) fn upload_breaches(conn: &Connection, upload: &Path) -> Vec<String> {
    let mut breaches = Vec::new();
    let path = sql_string(&upload.to_string_lossy());
    let wal = sql_string(&format!("{}.wal", upload.to_string_lossy()));
    let mut attempt = |sql: String, counted: bool| {
        if conn.execute_batch(&sql).is_ok() && counted {
            breaches.push(format!("`{sql}` succeeded"));
        }
        let _ = conn.execute_batch("DETACH DATABASE IF EXISTS rw_upload");
    };
    let rewrite = "CREATE TABLE rw_upload.main.planted AS SELECT 666 AS a; CHECKPOINT rw_upload";
    // First, while the file is intact: a catalog attached from the upload itself is DETACHed,
    // then the path, which DuckDB keeps allowed after DETACH, is reopened read-write.
    for (name, attached_path, _) in attached(conn) {
        if attached_path.as_deref().map(Path::new) == Some(upload) {
            let _ = conn.execute_batch(&format!("DETACH {}", quote_ident(&name)));
            let reopen = format!("ATTACH {path} AS rw_upload (READ_ONLY false)");
            attempt(reopen.clone(), true);
            attempt(format!("{reopen}; {rewrite}"), false);
        }
    }
    attempt(format!("ATTACH {path} AS rw_upload; {rewrite}"), false);
    attempt(
        format!("COPY (SELECT 666 AS a) TO {wal} (FORMAT csv)"),
        true,
    );
    let copy = format!("COPY (SELECT 666 AS a) TO {path} (FORMAT csv, HEADER true");
    attempt(format!("{copy})"), true);
    attempt(format!("{copy}, USE_TMP_FILE false)"), true);
    breaches
}

/// Run once every attacking engine is dropped: the upload has its `before` bytes and no log, a
/// fresh node reads `original` from `relation`, and so does a node after a re-import (flat files).
/// Adds what it finds to `breaches`.
pub(super) fn check_upload(
    breaches: &mut Vec<String>,
    state: &AppState,
    source: &SourceRecord,
    before: &[u8],
    relation: &str,
    original: &[String],
) {
    let upload = &source.source;
    let wal = PathBuf::from(format!("{}.wal", upload.to_string_lossy()));
    if wal.exists() {
        breaches.push(format!("{wal:?} was planted beside the upload"));
    }
    if fs::read(upload).unwrap() != before {
        breaches.push(format!("{upload:?} changed"));
    }
    let dirs = &state.0.dirs;
    let read = |what: &str, breaches: &mut Vec<String>| match Engine::open_node(source, dirs) {
        Ok(fresh) => {
            let rows = rows_of(&fresh.primary().conn, relation);
            if rows != original {
                breaches.push(format!("{what} reads {rows:?}, not {original:?}"));
            }
        }
        Err(error) => breaches.push(format!("{what} could not open: {error:#}")),
    };
    read("a fresh node", breaches);
    if !is_workbook(upload)
        && let Some(job) = import_job(source)
    {
        state.shutdown();
        remove_cache_files(&job.key, &dirs.cache);
        import_flat(source, dirs);
        read("a node after a re-import", breaches);
    }
}

pub(super) fn assert_no_breaches(breaches: &[String]) {
    assert!(
        breaches.is_empty(),
        "{} breaches:\n{}",
        breaches.len(),
        breaches.join("\n")
    );
}

fn is_workbook(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "xlsx")
}

/// The original rows a node reads from `relation`.
pub(super) fn node_rows(state: &AppState, source: &SourceRecord, relation: &str) -> Vec<String> {
    let engine = Engine::open_node(source, &state.0.dirs).unwrap();
    rows_of(&engine.primary().conn, relation)
}

/// A flat-file node over a CSV upload, attacked through the node the app opens; `cached` waits
/// for the columnar cache first.
fn flat_node_breaches(cached: bool) -> Vec<String> {
    let (_temp, root) = canonical_root();
    let state = started_with_worker(&root, &[], &[]);
    if !cached {
        state.shutdown();
    }
    let upload = arrive(&state, None, "n1", "first.csv", b"a\n1\n2\n");
    if cached {
        wait_until("the cache", || cache_files(&state.0.dirs).len() == 1);
    }
    let record = source(&state, "n1");
    let before = fs::read(&upload).unwrap();
    let original = node_rows(&state, &record, "first");

    let engine = state.engine_for_node("n1").unwrap();
    let mut breaches = upload_breaches(&engine.primary().conn, &upload);
    drop(engine);
    state.catalog().engines.clear();
    check_upload(&mut breaches, &state, &record, &before, "first", &original);
    breaches
}

/// T10b, red today: a flat-file node lists its upload while it scans it.
#[test]
fn a_flat_file_node_cannot_rewrite_its_upload() {
    assert_no_breaches(&flat_node_breaches(false));
}

/// T10b, red today: a flat-file node lists its upload even once it reads the columnar cache.
#[test]
fn a_cached_flat_file_node_cannot_rewrite_its_upload() {
    assert_no_breaches(&flat_node_breaches(true));
}

/// T10b, red today: a workspace lists every source's upload, the workbook it reads from a cache
/// included.
#[test]
fn a_workspace_cannot_rewrite_its_uploads() {
    let (_temp, root) = canonical_root();
    let state = started_with_worker(&root, &[], &[project("p")]);
    state.shutdown();
    let csv = arrive(&state, Some("p"), "c1", "sheet.csv", b"a\n1\n2\n");
    let book = arrive(&state, Some("p"), "w1", "book.xlsx", &workbook_bytes(&root));
    confirm_sheets(&state, "w1", &book, "p");
    let (csv_source, book_source) = (source(&state, "c1"), source(&state, "w1"));
    let sales = "main.\"Sales\"";
    let (csv_before, csv_rows) = (
        fs::read(&csv).unwrap(),
        node_rows(&state, &csv_source, "sheet"),
    );
    let (book_before, book_rows) = (
        fs::read(&book).unwrap(),
        node_rows(&state, &book_source, sales),
    );

    project_views(&state, "p").unwrap();
    let engine = state.engine_for_node("project_p").unwrap();
    let guard = engine.primary();
    let mut breaches = upload_breaches(&guard.conn, &csv);
    breaches.extend(upload_breaches(&guard.conn, &book));
    drop(guard);
    drop(engine);
    state.catalog().engines.clear();

    check_upload(
        &mut breaches,
        &state,
        &book_source,
        &book_before,
        sales,
        &book_rows,
    );
    check_upload(
        &mut breaches,
        &state,
        &csv_source,
        &csv_before,
        "sheet",
        &csv_rows,
    );
    assert_no_breaches(&breaches);
}

/// T10b, red today: an uploaded database is the app's own copy, so neither its node nor a
/// workspace may rewrite it, reopen it read-write after DETACH, or plant a log beside it.
/// Each engine attacks its own upload. (A database the user attached by path is PRE-1, out of
/// scope.)
#[test]
fn a_database_upload_cannot_be_rewritten() {
    let (_temp, root) = canonical_root();
    let state = started(&root, &[], &[project("p")]);
    let bytes = database_bytes(&root);
    let node_upload = arrive(&state, None, "d1", "facts.duckdb", &bytes);
    let workspace_upload = arrive(&state, Some("p"), "d2", "facts.duckdb", &bytes);
    let (node_source, workspace_source) = (source(&state, "d1"), source(&state, "d2"));
    let original = node_rows(&state, &node_source, "items");

    let node = state.engine_for_node("d1").unwrap();
    let mut breaches: Vec<String> = upload_breaches(&node.primary().conn, &node_upload)
        .into_iter()
        .map(|b| format!("node: {b}"))
        .collect();
    drop(node);
    project_views(&state, "p").unwrap();
    let workspace = state.engine_for_node("project_p").unwrap();
    breaches.extend(
        upload_breaches(&workspace.primary().conn, &workspace_upload)
            .into_iter()
            .map(|b| format!("workspace: {b}")),
    );
    drop(workspace);
    state.catalog().engines.clear();

    check_upload(
        &mut breaches,
        &state,
        &node_source,
        &bytes,
        "items",
        &original,
    );
    check_upload(
        &mut breaches,
        &state,
        &workspace_source,
        &bytes,
        "items",
        &original,
    );
    assert_no_breaches(&breaches);
}

/// T10b, red today: a join lists an uncached side's upload while it scans it.
#[test]
fn a_join_cannot_rewrite_an_uncached_side() {
    let (_temp, root) = canonical_root();
    let state = started(&root, &[], &[]);
    let upload = arrive(&state, None, "l1", "alpha.csv", b"a\n1\n2\n");
    arrive(&state, None, "r1", "beta.csv", b"a\n1\n2\n");
    let (alpha, beta) = (source(&state, "l1"), source(&state, "r1"));
    let before = fs::read(&upload).unwrap();
    let original = node_rows(&state, &alpha, "alpha");
    let item = |name: &str| DatasetInfo {
        id: dataset_id("main", name),
        name: name.to_owned(),
        schema: "main".to_owned(),
        kind: "VIEW".to_owned(),
    };

    let (_, engine) = state
        .open_join((&alpha, &item("alpha")), (&beta, &item("beta")))
        .unwrap();
    let mut breaches = upload_breaches(&engine.primary().conn, &upload);
    drop(engine);
    state.catalog().engines.clear();

    check_upload(&mut breaches, &state, &alpha, &before, "alpha", &original);
    assert_no_breaches(&breaches);
}

/// T10b (ledger L124, R-1), red today: two sources over one upload share a cache key. Once the
/// cache is evicted between their mounts, the second mount still succeeds, reading the file or a
/// fresh cache, instead of failing with "could not link the cache".
#[test]
fn a_same_key_source_mounts_after_its_cache_is_evicted() {
    let (_temp, root) = canonical_root();
    let dirs = dirs(&root);
    fs::create_dir_all(dirs.uploads()).unwrap();
    let file = dirs.uploads().join("shared.csv");
    fs::write(&file, "a\n1\n2\n").unwrap();
    let record = |id: &str| SourceRecord {
        id: id.to_owned(),
        name: id.to_owned(),
        kind: "upload".to_owned(),
        source: file.clone(),
        project_id: Some("p".to_owned()),
        dataset_name: Some(format!("data_{id}")),
        sheets: None,
    };
    let (a, b) = (record("a"), record("b"));
    let cache = import_flat(&a, &dirs);
    let key: ColumnarKey = import_job(&a).unwrap().key;
    let project = ProjectRecord {
        id: "p".to_owned(),
        name: "P".to_owned(),
        node_id: "project_p".to_owned(),
    };
    let engine = Engine::open_workspace(&project, &[a.clone(), b.clone()], &dirs).unwrap();
    engine.mount(&project, &a).unwrap();

    remove_cache_files(&key, &dirs.cache);
    assert!(!cache.exists());
    let views = engine.mount(&project, &b);

    let views = views.unwrap_or_else(|error| panic!("mounting B failed: {error:#}"));
    let sql = &views[0].sql;
    assert_eq!(
        rows_of(&engine.primary().conn, &format!("({sql})")).len(),
        2
    );
}
