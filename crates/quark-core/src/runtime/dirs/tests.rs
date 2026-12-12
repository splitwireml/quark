//! Tests for the data folders, spill configuration and lockdown.

use super::*;
use crate::shared::sql::{scan_expression, sql_string};
use std::path::Path;

fn count_rows(conn: &Connection, file: &Path) -> duckdb::Result<i64> {
    let scan = scan_expression(&file.to_string_lossy()).unwrap();
    conn.query_row(&format!("SELECT count(*) FROM {scan}"), [], |row| {
        row.get(0)
    })
}

#[test]
fn spill_folder_is_configured() {
    let root = tempfile::tempdir().unwrap();
    let dirs = Dirs {
        data: root.path().join("data"),
        cache: root.path().join("cache"),
    };
    let conn = Connection::open_in_memory().unwrap();

    configure_spill(&conn, &dirs).unwrap();

    assert!(dirs.spill().is_dir());
    let setting: String = conn
        .query_row("SELECT current_setting('temp_directory')", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(
        fs::canonicalize(setting).unwrap(),
        fs::canonicalize(dirs.spill()).unwrap()
    );
}

#[test]
fn dirs_name_the_expected_files() {
    let dirs = Dirs {
        data: PathBuf::from("/d"),
        cache: PathBuf::from("/c"),
    };
    assert_eq!(dirs.uploads(), Path::new("/d/uploads"));
    assert_eq!(dirs.spill(), Path::new("/c/duckdb-tmp"));
    assert_eq!(dirs.columnar(), Path::new("/c/columnar"));
    assert_eq!(dirs.projects_file(), Path::new("/d/projects.json"));
    assert_eq!(dirs.registry_file(), Path::new("/d/registry.json"));
}

#[test]
fn lockdown_allows_only_listed_files() {
    let root = tempfile::tempdir().unwrap();
    let allowed = root.path().join("it's.csv");
    let other = root.path().join("other.csv");
    fs::write(&allowed, "a\n1\n2\n").unwrap();
    fs::write(&other, "a\n1\n").unwrap();
    let conn = Connection::open_in_memory().unwrap();

    lock_down_paths(&conn, &[allowed.to_string_lossy().into_owned()]).unwrap();

    assert_eq!(count_rows(&conn, &allowed).unwrap(), 2);
    assert!(count_rows(&conn, &other).is_err());
}

#[test]
fn lockdown_allows_only_listed_directories() {
    let root = tempfile::tempdir().unwrap();
    let inside = root.path().join("in");
    let outside = root.path().join("out");
    fs::create_dir_all(&inside).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(inside.join("a.csv"), "a\n1\n").unwrap();
    fs::write(outside.join("b.csv"), "a\n1\n").unwrap();
    let conn = Connection::open_in_memory().unwrap();

    lock_down_dirs(&conn, &[inside.to_string_lossy().into_owned()]).unwrap();

    assert_eq!(count_rows(&conn, &inside.join("a.csv")).unwrap(), 1);
    assert!(count_rows(&conn, &outside.join("b.csv")).is_err());
}

#[test]
fn lockdown_cannot_be_undone() {
    let conn = Connection::open_in_memory().unwrap();

    lock_down_paths(&conn, &[]).unwrap();

    assert!(
        conn.execute_batch("SET enable_external_access = true")
            .is_err()
    );
    assert!(conn.execute_batch("SET allowed_paths = ['/']").is_err());
}

fn setting(conn: &Connection, name: &str) -> String {
    conn.query_row(
        &format!("SELECT current_setting({})::VARCHAR", sql_string(name)),
        [],
        |row| row.get(0),
    )
    .unwrap()
}

/// SEC-6: once locked down, no statement can change a setting, so a `SET` that slips past the
/// SQL guard cannot raise the memory cap or turn extension installs back on.
#[test]
fn lockdown_locks_the_configuration() {
    for (lock, what) in [
        (
            lock_down_paths as fn(&Connection, &[String]) -> Result<(), EngineError>,
            "paths",
        ),
        (lock_down_dirs, "dirs"),
    ] {
        let conn = Connection::open_in_memory().unwrap();

        lock(&conn, &[]).unwrap();

        assert!(
            conn.execute_batch("SET memory_limit = '1GB'").is_err(),
            "{what}"
        );
        assert!(conn.execute_batch("SET threads = 1").is_err(), "{what}");
        assert!(
            conn.execute_batch("SET autoinstall_known_extensions = true")
                .is_err(),
            "{what}"
        );
        assert_eq!(setting(&conn, "lock_configuration"), "true", "{what}");
    }
}

/// SEC-6, ledger L33: spilling stops at 32 GiB instead of 90% of the free disk.
#[test]
fn lockdown_caps_spilling_at_32_gib() {
    let expected = Connection::open_in_memory().unwrap();
    expected
        .execute_batch("SET max_temp_directory_size = '32GiB'")
        .unwrap();
    let conn = Connection::open_in_memory().unwrap();

    lock_down_paths(&conn, &[]).unwrap();

    assert_eq!(
        setting(&conn, "max_temp_directory_size"),
        setting(&expected, "max_temp_directory_size")
    );
}

/// SPL-22 T3 (plan case 3a, ledger L85 Q4): DuckDB passes a list of kept rowids as an exact filter
/// only up to `dynamic_or_filter_threshold` keys. Every connection opens with 1000, so a 51-row
/// page over NULLs reads its own rowids instead of every payload column.
fn threshold(conn: &Connection) -> String {
    conn.query_row(
        "SELECT current_setting('dynamic_or_filter_threshold')::VARCHAR",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn duckdb_config_sets_the_dynamic_or_filter_threshold_to_1000() {
    let conn = Connection::open_in_memory_with_flags(duckdb_config().unwrap()).unwrap();

    assert_eq!(threshold(&conn), "1000");
}
