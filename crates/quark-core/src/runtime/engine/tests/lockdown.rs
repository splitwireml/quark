//! SEC-5 and SEC-6 (SPL-23 batch 4): what a locked-down engine may read, where it spills, and
//! which settings it keeps.

use super::*;
use crate::runtime::registry::ProjectRecord;
use duckdb::Config;
use std::path::PathBuf;

pub(super) fn setting(conn: &Connection, name: &str) -> String {
    conn.query_row(
        &format!("SELECT current_setting({})::VARCHAR", sql_string(name)),
        [],
        |row| row.get(0),
    )
    .unwrap()
}

fn read_text(conn: &Connection, file: &Path) -> duckdb::Result<String> {
    let path = sql_string(&file.to_string_lossy());
    conn.query_row(
        &format!("SELECT content FROM read_text({path})"),
        [],
        |row| row.get(0),
    )
}

fn assert_permission_error(result: duckdb::Result<String>, what: &str) {
    match result {
        Ok(content) => panic!("{what}: the read succeeded with {content:?}"),
        Err(error) => assert!(
            error.to_string().contains("Permission Error"),
            "{what}: {error}"
        ),
    }
}

pub(super) fn node_record(id: &str, file: &Path, sheets: Option<&[&str]>) -> SourceRecord {
    SourceRecord {
        id: id.to_owned(),
        name: id.to_owned(),
        kind: "file".to_owned(),
        source: file.to_path_buf(),
        project_id: None,
        dataset_name: Some("data".to_owned()),
        sheets: sheets.map(|names| names.iter().map(|name| (*name).to_owned()).collect()),
    }
}

/// Two uploads in one folder, as `runtime/sources.rs` stores them.
pub(super) fn two_uploads(dirs: &Dirs) -> (PathBuf, PathBuf) {
    let uploads = dirs.uploads();
    fs::create_dir_all(&uploads).unwrap();
    let first = uploads.join("first.csv");
    let second = uploads.join("second.csv");
    fs::write(&first, "a\n1\n2\n").unwrap();
    fs::write(&second, "secret\nsibling data\n").unwrap();
    (first, second)
}

fn write_workbook(path: &Path) {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Sales").unwrap();
    sheet.write_string(0, 0, "a").unwrap();
    sheet.write_number(1, 0, 1.0).unwrap();
    sheet.write_number(2, 0, 2.0).unwrap();
    workbook.save(path).unwrap();
}

pub(super) fn workbook_upload(dirs: &Dirs) -> PathBuf {
    let book = dirs.uploads().join("book.xlsx");
    write_workbook(&book);
    book
}

pub(super) fn database_upload(dirs: &Dirs) -> PathBuf {
    let database = dirs.uploads().join("x.duckdb");
    Connection::open(&database)
        .unwrap()
        .execute_batch("CREATE TABLE items AS SELECT 1 AS a")
        .unwrap();
    database
}

fn row_count(engine: &Engine, sql: &str) -> i64 {
    engine
        .primary()
        .conn
        .query_row(sql, [], |row| row.get(0))
        .unwrap()
}

/// SEC-5: a flat-file node may read its own file, never a sibling upload in the same folder.
#[test]
fn flat_file_node_cannot_read_a_sibling_upload() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, second) = two_uploads(&dirs);

    let engine = Engine::open_node(&node_record("s1", &first, None), &dirs).unwrap();

    assert_eq!(row_count(&engine, "SELECT count(*) FROM data"), 2);
    let guard = engine.primary();
    assert!(read_text(&guard.conn, &first).is_ok());
    assert_permission_error(read_text(&guard.conn, &second), "the sibling upload");
    let every_upload = dirs.uploads().join("*");
    assert_permission_error(read_text(&guard.conn, &every_upload), "a glob over uploads");
}

/// SEC-5: a workbook node reads its sheets from its attached cache, so it may read no upload at
/// all.
#[test]
fn workbook_node_cannot_read_other_uploads() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, second) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);

    let engine = Engine::open_node(&node_record("w1", &book, Some(&["Sales"])), &dirs).unwrap();

    assert_eq!(row_count(&engine, "SELECT count(*) FROM main.\"Sales\""), 2);
    let guard = engine.primary();
    assert_permission_error(read_text(&guard.conn, &first), "a CSV upload");
    assert_permission_error(read_text(&guard.conn, &second), "another CSV upload");
    assert_permission_error(read_text(&guard.conn, &book), "the workbook itself");
}

/// SEC-5: the engine's spill folder sits inside `duckdb-tmp`, is its own, and goes when the
/// engine drops. Returns the folder so a caller can compare engines.
fn spill_folder(engine: &Engine, dirs: &Dirs) -> PathBuf {
    let folder = PathBuf::from(setting(&engine.primary().conn, "temp_directory"));
    assert!(folder.is_dir(), "spill folder {folder:?} is missing");
    let shared = fs::canonicalize(dirs.spill()).unwrap();
    let canonical = fs::canonicalize(&folder).unwrap();
    assert_ne!(
        canonical, shared,
        "the engine spills into the shared folder"
    );
    assert_eq!(canonical.parent(), Some(shared.as_path()), "{folder:?}");
    folder
}

fn assert_spill_folder_removed_on_drop(engine: Engine, dirs: &Dirs) {
    let folder = spill_folder(&engine, dirs);
    drop(engine);
    assert!(!folder.exists(), "{folder:?} outlived its engine");
}

/// Review P2-2 (ledger L60): a result build's clone holds the spill guard, so the folder outlives
/// the engine while the clone lives and goes with the last holder.
#[test]
fn spill_folder_outlives_its_engine_while_a_holder_remains() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, _) = two_uploads(&dirs);
    let engine = Engine::open_node(&node_record("s1", &first, None), &dirs).unwrap();
    let folder = spill_folder(&engine, &dirs);
    let holder = engine.spill.clone().unwrap();

    drop(engine);
    assert!(folder.is_dir(), "the folder went while a holder lived");
    drop(holder);
    assert!(!folder.exists(), "{folder:?} outlived its last holder");
}

#[test]
fn flat_file_node_spills_to_its_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, second) = two_uploads(&dirs);
    let engine = Engine::open_node(&node_record("s1", &first, None), &dirs).unwrap();
    let other = Engine::open_node(&node_record("s2", &second, None), &dirs).unwrap();

    let own = spill_folder(&engine, &dirs);
    let theirs = spill_folder(&other, &dirs);
    assert_ne!(own, theirs);
    let spilled = theirs.join("spill.csv");
    fs::write(&spilled, "a\n1\n").unwrap();
    assert_permission_error(
        read_text(&engine.primary().conn, &spilled),
        "another engine's spill file",
    );

    assert_spill_folder_removed_on_drop(engine, &dirs);
    assert!(
        theirs.is_dir(),
        "dropping one engine removed another's folder"
    );
}

#[test]
fn workbook_node_spills_to_its_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    fs::create_dir_all(dirs.uploads()).unwrap();
    let book = workbook_upload(&dirs);
    let engine = Engine::open_node(&node_record("w1", &book, Some(&["Sales"])), &dirs).unwrap();

    assert_spill_folder_removed_on_drop(engine, &dirs);
}

#[test]
fn database_node_spills_to_its_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    fs::create_dir_all(dirs.uploads()).unwrap();
    let database = database_upload(&dirs);
    let engine = Engine::open_node(&node_record("d1", &database, None), &dirs).unwrap();

    assert_spill_folder_removed_on_drop(engine, &dirs);
}

#[test]
fn workspace_spills_to_its_own_folder() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, _) = two_uploads(&dirs);
    let project = ProjectRecord {
        id: "p1".to_owned(),
        name: "P1".to_owned(),
        node_id: "n1".to_owned(),
    };
    let engine =
        Engine::open_workspace(&project, &[node_record("s1", &first, None)], &dirs).unwrap();

    assert_spill_folder_removed_on_drop(engine, &dirs);
}

/// An engine can be reopened while the old one is still held (eviction, reload); the old one's
/// drop must not remove the folder the new one spills into.
#[test]
fn two_engines_on_one_node_spill_apart() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, _) = two_uploads(&dirs);
    let record = node_record("s1", &first, None);
    let old = Engine::open_node(&record, &dirs).unwrap();
    let new = Engine::open_node(&record, &dirs).unwrap();

    let new_folder = spill_folder(&new, &dirs);
    assert_ne!(spill_folder(&old, &dirs), new_folder);
    drop(old);
    assert!(new_folder.is_dir());
}

/// SEC-6: no engine can fetch, autoload or trust an extension, whatever its kind.
fn assert_extensions_locked(engine: &Engine, what: &str) {
    let guard = engine.primary();
    for name in [
        "autoinstall_known_extensions",
        "autoload_known_extensions",
        "allow_community_extensions",
    ] {
        assert_eq!(setting(&guard.conn, name), "false", "{what}: {name}");
    }
    assert!(
        guard
            .conn
            .execute_batch("SET memory_limit = '1GB'")
            .is_err(),
        "{what}: the configuration is not locked"
    );
}

#[test]
fn every_engine_kind_has_extensions_and_configuration_locked() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, _) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);
    let database = database_upload(&dirs);
    let project = ProjectRecord {
        id: "p1".to_owned(),
        name: "P1".to_owned(),
        node_id: "n1".to_owned(),
    };
    let flat = node_record("s1", &first, None);

    let engines = [
        ("flat file", Engine::open_node(&flat, &dirs).unwrap()),
        (
            "workbook",
            Engine::open_node(&node_record("w1", &book, Some(&["Sales"])), &dirs).unwrap(),
        ),
        (
            "database",
            Engine::open_node(&node_record("d1", &database, None), &dirs).unwrap(),
        ),
        (
            "workspace",
            Engine::open_workspace(&project, std::slice::from_ref(&flat), &dirs).unwrap(),
        ),
    ];
    for (what, engine) in &engines {
        assert_extensions_locked(engine, what);
    }
}

/// Guard: Quark's extensions are compiled in, so a connection with autoload and autoinstall off,
/// and an empty extension folder, still has them. (`install_mode` alone is not proof: a stray
/// `~/.duckdb/extensions` install makes a built-in extension report `REPOSITORY`.)
#[test]
fn icu_parquet_and_json_are_statically_linked() {
    let empty = tempfile::tempdir().unwrap();
    let config = Config::default()
        .with("autoinstall_known_extensions", "false")
        .unwrap()
        .with("autoload_known_extensions", "false")
        .unwrap()
        .with("extension_directory", empty.path().to_string_lossy())
        .unwrap();
    let conn = Connection::open_in_memory_with_flags(config).unwrap();
    for name in ["icu", "parquet", "json"] {
        let loaded: bool = conn
            .query_row(
                "SELECT loaded FROM duckdb_extensions() WHERE extension_name = ?",
                [name],
                |row| row.get(0),
            )
            .unwrap();
        assert!(loaded, "{name} is not built in");
    }
    let parquet = empty.path().join("x.parquet");
    conn.execute_batch(&format!(
        "COPY (SELECT 1 AS a) TO {} (FORMAT parquet)",
        sql_string(&parquet.to_string_lossy())
    ))
    .unwrap();
    let (rows, json, hour): (i64, String, String) = conn
        .query_row(
            &format!(
                "SELECT (SELECT count(*) FROM read_parquet({})), \
                 json_object('a', 1)::VARCHAR, \
                 strftime(timezone('Asia/Dubai', TIMESTAMPTZ '2024-01-01 06:00:00+00'), '%H')",
                sql_string(&parquet.to_string_lossy())
            ),
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (rows, json.as_str(), hour.as_str()),
        (1, r#"{"a":1}"#, "10")
    );
}

/// Guard: a locked-down node still reads parquet and JSON and converts time zones (ICU).
#[test]
fn locked_nodes_still_read_parquet_json_and_time_zones() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    fs::create_dir_all(dirs.uploads()).unwrap();
    let parquet = dirs.uploads().join("x.parquet");
    Connection::open_in_memory()
        .unwrap()
        .execute_batch(&format!(
            "COPY (SELECT 1 AS a UNION ALL SELECT 2) TO {} (FORMAT parquet)",
            sql_string(&parquet.to_string_lossy())
        ))
        .unwrap();
    let json = dirs.uploads().join("x.json");
    fs::write(&json, r#"[{"a":1},{"a":2},{"a":3}]"#).unwrap();

    let parquet_node = Engine::open_node(&node_record("p1", &parquet, None), &dirs).unwrap();
    let json_node = Engine::open_node(&node_record("j1", &json, None), &dirs).unwrap();

    assert_eq!(row_count(&parquet_node, "SELECT count(*) FROM data"), 2);
    assert_eq!(row_count(&json_node, "SELECT count(*) FROM data"), 3);
    let hour: String = parquet_node
        .primary()
        .conn
        .query_row(
            "SELECT strftime(timezone('Asia/Dubai', TIMESTAMPTZ '2024-01-01 06:00:00+00'), '%H')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(hour, "10");
}
