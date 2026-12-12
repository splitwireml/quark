//! Tests for deleting sources: engines released, files and caches removed, registry kept intact.

use crate::runtime::registry::load_registry;
use crate::runtime::state::fixtures::*;
use serde_json::json;
use std::path::PathBuf;

mod workbook;
use workbook::{confirm_workbook, sheet_rows, workbook_cache, workbook_file};

#[test]
fn delete_rules() {
    let root = tempfile::tempdir().unwrap();
    let mut gone = entry(root.path(), "gone", Some("a"));
    gone["source"] = json!(root.path().join("missing.csv").to_string_lossy());
    let mut kept = entry(root.path(), "b1", Some("b"));
    kept["future"] = json!({"x": [1]});
    let legacy = entry(root.path(), "legacy", None);
    let attached = entry(root.path(), "a1", Some("a"));
    let attached_file = PathBuf::from(attached["source"].as_str().unwrap());
    let state = started(
        root.path(),
        &[legacy, attached, kept, gone],
        &[project("a"), project("b")],
    );

    let node_missing = (404, "Node not found".to_owned());
    assert_eq!(
        failure(state.delete_source("nope", "a1")),
        (404, "Project not found".to_owned())
    );
    for (project, node) in [
        ("a", "nope"),
        ("b", "a1"),
        ("default", "a1"),
        ("a", "gone"),
        ("a", "legacy"),
    ] {
        assert_eq!(
            failure(state.delete_source(project, node)),
            node_missing,
            "{project}/{node}"
        );
    }
    assert_eq!(state.catalog().registry.len(), 4);

    state.delete_source("a", "a1").unwrap();

    assert!(attached_file.exists(), "only uploads lose their file");
    assert_eq!(failure(state.delete_source("a", "a1")), node_missing);
    state.delete_source("default", "legacy").unwrap();
    let saved = load_registry(&state.0.dirs.registry_file());
    let left: Vec<_> = saved
        .iter()
        .map(|record| record["id"].as_str().unwrap())
        .collect();
    assert_eq!(left, ["b1", "gone"]);
    assert_eq!(saved[0]["future"], json!({"x": [1]}));
    let catalog = state.catalog();
    assert_eq!(catalog.sources_of("a").count(), 0);
    assert_eq!(catalog.sources_of("b").count(), 1);
}

#[test]
fn deleting_source_removes_cache_files() {
    let root = tempfile::tempdir().unwrap();
    let sources = [entry(root.path(), "s", Some("p"))];
    let state = started_with_worker(root.path(), &sources, &[project("p")]);
    mount_and_wait_for_cache(&state, 1);

    state.delete_source("p", "s").unwrap();

    assert!(cache_files(&state.0.dirs).is_empty());
    state.shutdown();
}

#[test]
fn cache_shared_with_another_source_survives_a_delete() {
    let root = tempfile::tempdir().unwrap();
    let first = entry(root.path(), "s", Some("p"));
    let mut second = first.clone();
    second["id"] = json!("t");
    let state = started_with_worker(root.path(), &[first, second], &[project("p")]);
    mount_and_wait_for_cache(&state, 1);

    state.delete_source("p", "s").unwrap();
    assert_eq!(cache_files(&state.0.dirs).len(), 1);
    state.delete_source("p", "t").unwrap();

    assert!(cache_files(&state.0.dirs).is_empty());
    state.shutdown();
}

/// A project `p` with one CSV source and another source ready to register.
fn project_and_source(
    root: &std::path::Path,
) -> (
    crate::runtime::AppState,
    crate::runtime::registry::SourceRecord,
) {
    let state = started(root, &[entry(root, "a", Some("p"))], &[project("p")]);
    let raw = entry(root, "extra", Some("p"));
    let source =
        crate::runtime::registry::SourceRecord::from_raw(raw.as_object().unwrap()).unwrap();
    (state, source)
}

fn register(
    state: &crate::runtime::AppState,
    source: crate::runtime::registry::SourceRecord,
) -> crate::error::ApiResult<()> {
    let engine = state.open_node_engine(&source)?;
    state.register_source(source.clone(), source.to_raw(), engine)
}

/// #37: registering a source drops the project's old workspace engine, which closes its
/// connections. That drop must run after the catalog lock is released.
#[test]
fn catalog_is_free_while_register_source_drops_the_workspace_engine() {
    let root = tempfile::tempdir().unwrap();
    let (state, source) = project_and_source(root.path());
    drop(state.engine_for_node("project_p").unwrap());
    assert!(state.catalog().engines.contains_key("project_p"));

    let attacher = state.clone();
    let (free, attached) = catalog_free_during(&state, "workspace_engine_drop", move || {
        register(&attacher, source)
    });

    attached.unwrap();
    assert!(
        free,
        "the catalog stayed locked while register_source dropped the old workspace engine"
    );
    assert!(!state.catalog().engines.contains_key("project_p"));
}

/// #37: registering a source queues its import, which touches the cache folder and the
/// columnar worker's lock. That must run after the catalog lock is released.
#[test]
fn catalog_is_free_while_register_source_queues_the_import() {
    let root = tempfile::tempdir().unwrap();
    let (state, source) = project_and_source(root.path());

    let attacher = state.clone();
    let (free, attached) =
        catalog_free_during(&state, "queue_import", move || register(&attacher, source));

    attached.unwrap();
    assert!(
        free,
        "the catalog stayed locked while register_source queued the import"
    );
    assert_eq!(state.catalog().sources_of("p").count(), 2);
}

/// Pauses a registration in its slow step, recording whether it queues an import.
fn paused_registration(
    state: &crate::runtime::AppState,
    source: crate::runtime::registry::SourceRecord,
    step: &'static str,
) -> (
    std::sync::mpsc::Receiver<()>,
    std::sync::mpsc::Sender<()>,
    std::thread::JoinHandle<bool>,
) {
    use crate::runtime::state::set_pause_hook;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::mpsc;

    let engine = state.open_node_engine(&source).unwrap();
    let state = state.clone();
    let (paused_tx, paused) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let queued = Rc::new(Cell::new(false));
        let seen = Rc::clone(&queued);
        let first = Cell::new(true);
        set_pause_hook(move |at| {
            if at == "queue_import" {
                seen.set(true);
            }
            if at == step && first.replace(false) {
                paused_tx.send(()).unwrap();
                release_rx.recv_timeout(WAIT).unwrap();
            }
        });
        let record = source.to_raw();
        state.register_source(source, record, engine).unwrap();
        queued.get()
    });
    (paused, release, handle)
}

#[test]
fn register_source_skips_import_if_deleted_while_workspace_drops() {
    use crate::runtime::registry::SourceRecord;

    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[project("p")]);
    drop(state.engine_for_node("project_p").unwrap());
    let raw = entry(root.path(), "s", Some("p"));
    let source = SourceRecord::from_raw(raw.as_object().unwrap()).unwrap();
    let (paused, release, handle) = paused_registration(&state, source, "workspace_engine_drop");
    paused.recv_timeout(WAIT).unwrap();

    state.delete_source("p", "s").unwrap();
    release.send(()).unwrap();

    assert!(!handle.join().unwrap(), "a deleted source was imported");
    assert!(state.catalog().sources.is_empty());
    assert!(load_registry(&state.0.dirs.registry_file()).is_empty());
}

#[test]
fn register_source_skips_import_if_replaced_while_workspace_drops() {
    use crate::runtime::registry::SourceRecord;

    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[project("p")]);
    drop(state.engine_for_node("project_p").unwrap());
    let raw = entry(root.path(), "s", Some("p"));
    let source = SourceRecord::from_raw(raw.as_object().unwrap()).unwrap();
    let (paused, release, handle) = paused_registration(&state, source, "workspace_engine_drop");
    paused.recv_timeout(WAIT).unwrap();

    state.delete_source("p", "s").unwrap();
    let mut replacement = entry(root.path(), "new", Some("p"));
    replacement["id"] = json!("s");
    let source = SourceRecord::from_raw(replacement.as_object().unwrap()).unwrap();
    let engine = state.open_node_engine(&source).unwrap();
    state
        .register_source(source.clone(), source.to_raw(), engine)
        .unwrap();
    release.send(()).unwrap();

    assert!(
        !handle.join().unwrap(),
        "the superseded source was imported"
    );
    assert_eq!(state.catalog().sources, [source]);
}

#[test]
fn register_source_with_same_id_keeps_the_first_publication() {
    use crate::runtime::registry::SourceRecord;
    use std::sync::Arc;

    let root = tempfile::tempdir().unwrap();
    let state = started(root.path(), &[], &[]);
    let raw = entry(root.path(), "s", None);
    let source = SourceRecord::from_raw(raw.as_object().unwrap()).unwrap();
    let (paused, release, handle) = paused_registration(&state, source.clone(), "queue_import");
    paused.recv_timeout(WAIT).unwrap();
    let published = Arc::clone(&state.catalog().engines["s"]);

    let mut replacement = entry(root.path(), "new", None);
    replacement["id"] = json!("s");
    let other = SourceRecord::from_raw(replacement.as_object().unwrap()).unwrap();
    let engine = state.open_node_engine(&other).unwrap();
    state
        .register_source(other.clone(), other.to_raw(), engine)
        .unwrap();
    release.send(()).unwrap();
    assert!(handle.join().unwrap());

    let catalog = state.catalog();
    assert_eq!(catalog.sources.as_slice(), std::slice::from_ref(&source));
    assert_eq!(catalog.registry, [source.to_raw()]);
    assert!(Arc::ptr_eq(&catalog.engines["s"], &published));
    assert_eq!(
        load_registry(&state.0.dirs.registry_file()),
        catalog.registry
    );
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
