//! SPL-24 T10b fixes (ledger L126): where an engine links its uploads, and what it lets go.
// P2-1: a hard link can't cross volumes, so an engine links each upload in its own folder on the
// uploads' volume, `data/links/<uuid>`, not in its spill folder under the cache root.

use super::seal::{
    arrive, canonical_root, confirm_sheets, database_bytes, node_rows, source, workbook_bytes,
};
use crate::relation::describe::DatasetInfo;
use crate::runtime::AppState;
use crate::runtime::dirs::Dirs;
use crate::runtime::engine::tests::cache_seal::rows_of;
use crate::runtime::registry::SourceRecord;
use crate::runtime::state::fixtures::*;
use crate::shared::ids::dataset_id;
use std::fs;
use std::path::{Path, PathBuf};

fn item(name: &str) -> DatasetInfo {
    DatasetInfo {
        id: dataset_id("main", name),
        name: name.to_owned(),
        schema: "main".to_owned(),
        kind: "VIEW".to_owned(),
    }
}

/// Every file under `folder`, at any depth.
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// P2-1: the data and cache folders sit on different roots, as with `QUARK_DATA_DIR` on another
/// drive or a tmpfs `~/.cache`. Every upload kind still opens in a node, a workspace and a join,
/// and no engine links an upload anywhere under the cache root, where the link would cross
/// volumes. Two temporary folders share a volume, so the last check stands in for EXDEV; set
/// `QUARK_TEST_CACHE_VOLUME` to a folder on another volume to run it across a real one.
#[test]
fn uploads_open_when_data_and_cache_are_on_different_roots() {
    let (_data_temp, data_root) = canonical_root();
    let cache_temp = match std::env::var_os("QUARK_TEST_CACHE_VOLUME") {
        Some(volume) => tempfile::tempdir_in(volume).unwrap(),
        None => tempfile::tempdir().unwrap(),
    };
    let dirs = Dirs {
        data: data_root.join("data"),
        cache: fs::canonicalize(cache_temp.path()).unwrap().join("cache"),
    };
    write(&dirs.registry_file(), "[]");
    write(
        &dirs.projects_file(),
        &serde_json::json!([project("p")]).to_string(),
    );
    let state = AppState::load(dirs.clone()).unwrap();
    state.shutdown();
    let csv = arrive(&state, Some("p"), "c1", "sheet.csv", b"a\n1\n2\n");
    let db = arrive(
        &state,
        Some("p"),
        "d1",
        "facts.duckdb",
        &database_bytes(&data_root),
    );
    let book = arrive(
        &state,
        Some("p"),
        "w1",
        "book.xlsx",
        &workbook_bytes(&data_root),
    );
    confirm_sheets(&state, "w1", &book, "p");
    let (csv_source, db_source) = (source(&state, "c1"), source(&state, "d1"));
    let expected = ["{'a': 1}", "{'a': 2}"];
    // A workbook reads its numbers as doubles.
    let read = |rows: Vec<String>| -> Vec<String> {
        rows.iter().map(|row| row.replace(".0}", "}")).collect()
    };

    for (record, relation) in [
        (&csv_source, "sheet"),
        (&db_source, "items"),
        (&source(&state, "w1"), "main.\"Sales\""),
    ] {
        assert_eq!(
            read(node_rows(&state, record, relation)),
            expected,
            "{relation}"
        );
    }
    let views = project_views(&state, "p").unwrap();
    assert_eq!(views.len(), 3);
    let workspace = state.engine_for_node("project_p").unwrap();
    for view in &views {
        let relation = format!("({})", view.sql);
        assert_eq!(
            read(rows_of(&workspace.primary().conn, &relation)),
            expected
        );
    }
    let (_, join) = state
        .open_join((&csv_source, &item("sheet")), (&db_source, &item("items")))
        .unwrap();
    for side in ["left_source.sheet", "right_source.items"] {
        assert_eq!(rows_of(&join.primary().conn, side), expected);
    }

    let uploads = [&csv, &db, &book].map(|upload| upload.file_name().unwrap().to_owned());
    let crossing: Vec<_> = files_under(&dirs.cache)
        .into_iter()
        .filter(|file| {
            file.file_name()
                .is_some_and(|name| uploads.contains(&name.to_owned()))
        })
        .collect();
    assert!(
        crossing.is_empty(),
        "uploads linked under the cache root: {crossing:?}"
    );
    let linked = files_under(&dirs.links());
    for name in &uploads[..2] {
        assert!(
            linked.iter().any(|file| file.file_name() == Some(name)),
            "{name:?} is linked in a links folder: {linked:?}"
        );
    }
    drop((workspace, join));
}

/// An engine links folder's name: 32 hex digits, a simple UUID.
const STALE: &str = "0123456789abcdef0123456789abcdef";

/// N-2 (ledger L128): start-up removes only `<32-hex>` engine folders from `links/`, so a
/// user's own `links/` in the data folder keeps everything else.
#[test]
fn startup_sweeps_only_engine_folders_from_links() {
    let (_temp, root) = canonical_root();
    let links = dirs(&root).links();
    let stale = links.join(STALE).join("old.csv");
    let notes = links.join("notes.txt");
    let mine = links.join("mine").join("keep.txt");
    for file in [&stale, &notes, &mine] {
        write(file, "a\n1\n");
    }

    let _state = started(&root, &[], &[]);

    assert!(
        !links.join(STALE).exists(),
        "the stale engine folder survived"
    );
    assert!(notes.is_file(), "links/notes.txt went");
    assert!(mine.is_file(), "links/mine/ went");
}

/// P2-1: an engine's links folder goes when the engine drops, and start-up clears what a crash
/// left in `links/`.
#[test]
fn the_links_folder_goes_with_its_engine_and_at_startup() {
    let (_temp, root) = canonical_root();
    let stale = dirs(&root).links().join(STALE).join("old.csv");
    write(&stale, "a\n666\n");
    let state = started(&root, &[], &[]);
    let links = state.0.dirs.links();
    assert!(links.is_dir());
    assert_eq!(
        fs::read_dir(&links).unwrap().count(),
        0,
        "start-up clears links/"
    );

    let upload = arrive(&state, None, "n1", "first.csv", b"a\n1\n");
    let engine = state.engine_for_node("n1").unwrap();
    let folder = engine.spill.as_ref().unwrap().links().to_path_buf();
    assert!(folder.starts_with(&links));
    assert!(folder.join(upload.file_name().unwrap()).is_file());
    drop(engine);
    state.catalog().engines.clear();

    assert!(!folder.exists(), "{folder:?} outlived its engine");
}

/// P3-1: deleting a source drops the kept joins that read its file, so none pins the deleted
/// upload or serves its rows. A join over other files stays.
#[test]
fn deleting_a_source_drops_kept_joins_over_its_file() {
    let (_temp, root) = canonical_root();
    let state = started(&root, &[], &[]);
    let alpha_file = arrive(&state, None, "l1", "alpha.csv", b"a\n1\n");
    arrive(&state, None, "r1", "beta.csv", b"a\n1\n");
    arrive(&state, None, "g1", "gamma.csv", b"a\n1\n");
    let [alpha, beta, gamma] = ["l1", "r1", "g1"].map(|id| source(&state, id));
    let (over_alpha, engine) = state
        .open_join((&alpha, &item("alpha")), (&beta, &item("beta")))
        .unwrap();
    state.keep_join(&over_alpha, &engine);
    let alpha_links = engine.spill.as_ref().unwrap().links().to_path_buf();
    drop(engine);
    let (other, engine) = state
        .open_join((&beta, &item("beta")), (&gamma, &item("gamma")))
        .unwrap();
    state.keep_join(&other, &engine);
    drop(engine);

    state.delete_source("default", "l1").unwrap();

    let mut catalog = state.catalog();
    assert!(
        catalog.joins.get(&over_alpha).is_none(),
        "the join over alpha is kept"
    );
    assert!(
        catalog.joins.get(&other).is_some(),
        "the join over beta and gamma went"
    );
    drop(catalog);
    assert!(!alpha_file.exists());
    assert!(!alpha_links.exists(), "the join's link still pins alpha");
}

/// R-1 (ledger L128): a kept join that reads a side from its columnar cache goes too, when
/// that side's source is deleted.
#[test]
fn deleting_a_source_drops_kept_joins_over_its_cache() {
    let (_temp, root) = canonical_root();
    let state = started_with_worker(&root, &[], &[]);
    let alpha_file = arrive(&state, None, "l1", "alpha.csv", b"a\n1\n");
    arrive(&state, None, "r1", "beta.csv", b"a\n1\n");
    wait_until("both caches", || cache_files(&state.0.dirs).len() == 2);
    let [alpha, beta] = ["l1", "r1"].map(|id| source(&state, id));
    let (id, engine) = state
        .open_join((&alpha, &item("alpha")), (&beta, &item("beta")))
        .unwrap();
    assert!(
        !engine.source_files.contains(&alpha_file),
        "the join reads alpha's upload, not its cache: {:?}",
        engine.source_files
    );
    state.keep_join(&id, &engine);
    drop(engine);

    state.delete_source("default", "l1").unwrap();

    assert!(
        state.catalog().joins.get(&id).is_none(),
        "the join over alpha's cache still answers"
    );
}

/// P3-4: an upload outside `uploads/` (a data folder moved with its registry) escapes the
/// start-up seal; mounting it seals it before any engine links it.
#[test]
fn an_unsealed_upload_outside_uploads_is_sealed_when_mounted() {
    let (_temp, root) = canonical_root();
    let moved = root.join("old-data").join("uploads").join("m1.csv");
    write(&moved, "a\n1\n");
    let record = SourceRecord {
        id: "m1".to_owned(),
        name: "moved.csv".to_owned(),
        kind: "upload".to_owned(),
        source: moved.clone(),
        project_id: Some("p".to_owned()),
        dataset_name: None,
        sheets: None,
    };
    let state = started(&root, &[record.to_raw().into()], &[project("p")]);
    assert!(!fs::metadata(&moved).unwrap().permissions().readonly());

    project_views(&state, "p").unwrap();

    assert!(fs::metadata(&moved).unwrap().permissions().readonly());
}
