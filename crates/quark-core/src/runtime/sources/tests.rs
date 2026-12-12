//! Tests for deleting sources: engines released, files and caches removed, registry kept intact.

use crate::runtime::registry::load_registry;
use crate::runtime::state::fixtures::*;
use serde_json::json;
use std::path::PathBuf;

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
