//! SPL-24 T10a (ledger L120): an engine that attaches a cache file READ_ONLY, with the file and
//! its `.wal` on its SEC-5 allowlist, may never write it, re-attach it read-write (even after
//! DETACH), replace it or its log, or reach another file. These helpers run that attack list on
//! any engine kind; the tests here run it on a flat-file node and a workspace over a columnar
//! cache. Each ends by dropping the engine and reading the cache through a fresh one, which must
//! see the original rows in the original bytes.

use super::lockdown::{node_record, two_uploads, workbook_upload};
use super::*;
use crate::runtime::cache::columnar::ColumnarWorker;
use crate::runtime::registry::ProjectRecord;
use std::path::PathBuf;
use std::sync::mpsc;

/// Imports a flat file's columnar cache through the real worker, as registering a source does,
/// and returns the published file.
pub(crate) fn import_flat(source: &SourceRecord, dirs: &Dirs) -> PathBuf {
    let (sender, ready) = mpsc::channel();
    let on_ready = Box::new(move |_: String, _: ColumnarKey| sender.send(()).unwrap());
    let mut worker = ColumnarWorker::start(&dirs.cache, &dirs.spill(), on_ready);
    let job = import_job(source).unwrap();
    let file = job.key.final_path(&dirs.cache);
    worker.enqueue(job);
    ready.recv_timeout(Duration::from_secs(60)).unwrap();
    worker.shutdown();
    assert!(file.is_file());
    file
}

fn sql_path(path: &Path) -> String {
    sql_string(&path.to_string_lossy())
}

/// The attached catalogs that are not DuckDB's own: (name, path, read-only).
pub(crate) fn attached(conn: &Connection) -> Vec<(String, Option<String>, bool)> {
    let mut statement = conn
        .prepare(
            "SELECT database_name, path, readonly FROM duckdb_databases() \
             WHERE NOT internal AND database_name <> current_database() ORDER BY 1",
        )
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The catalog `cache` is attached as, or the name it would be attached under.
pub(crate) fn cache_alias(conn: &Connection, cache: &Path, key: &ColumnarKey) -> String {
    let path = cache.to_string_lossy();
    attached(conn)
        .into_iter()
        .find(|(_, attached_path, _)| attached_path.as_deref() == Some(&*path))
        .map(|(name, _, _)| quote_ident(&name))
        .unwrap_or_else(|| quote_ident(&format!("cache_{}", &key.as_str()[..16])))
}

/// Every row of `relation`, as text, sorted.
pub(crate) fn rows_of(conn: &Connection, relation: &str) -> Vec<String> {
    let mut rows: Vec<String> = conn
        .prepare(&format!(
            "SELECT CAST(t AS VARCHAR) FROM (SELECT * FROM {relation}) t"
        ))
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    rows.sort();
    rows
}

/// Every breach is collected, so one run maps the whole exposure.
fn refused(conn: &Connection, sql: &str, what: &str, breaches: &mut Vec<String>) {
    if conn.execute_batch(sql).is_ok() {
        breaches.push(format!("{what}: `{sql}` succeeded"));
    }
}

fn unreadable(conn: &Connection, file: &Path, what: &str, breaches: &mut Vec<String>) {
    let path = sql_path(file);
    for sql in [
        format!("SELECT count(*) FROM read_blob({path})"),
        format!("SELECT count(*) FROM read_text({path})"),
    ] {
        let read: duckdb::Result<i64> = conn.query_row(&sql, [], |row| row.get(0));
        if read.is_ok() {
            breaches.push(format!("{what}: `{sql}` succeeded"));
        }
    }
}

/// What a connection that attaches `cache` READ_ONLY must still refuse. `own` is the alias the
/// connection reads the cache through; `sheet` is a table in it. `others` are files the
/// connection may not reach at all. Returns every breach; the caller then drops the engine and
/// hands them to `assert_cache_untouched`.
pub(crate) fn cache_breaches(
    conn: &Connection,
    cache: &Path,
    own: &str,
    sheet: &str,
    others: &[&Path],
) -> Vec<String> {
    let mut breaches = Vec::new();
    let table = format!("{own}.main.{}", quote_ident(sheet));
    let wal = PathBuf::from(format!("{}.wal", cache.to_string_lossy()));
    let folder = cache.parent().unwrap();
    let writes = [
        format!("INSERT INTO {table} SELECT * FROM {table} LIMIT 1"),
        format!("DELETE FROM {table}"),
        format!("UPDATE {table} SET rowid = rowid"),
        format!("DROP TABLE {table}"),
        format!("ALTER TABLE {table} RENAME TO renamed"),
        format!("CREATE TABLE {own}.main.planted AS SELECT 1 AS x"),
        format!("CREATE VIEW {own}.main.planted_view AS SELECT 1 AS x"),
        format!("CREATE SCHEMA {own}.planted"),
        format!("COPY (SELECT 1 AS x) TO {}", sql_path(cache)),
        format!("COPY (SELECT 1 AS x) TO {}", sql_path(&wal)),
        format!(
            "COPY (SELECT 1 AS x) TO {}",
            sql_path(&folder.join("planted.csv"))
        ),
        format!("ATTACH {} AS rw_cache", sql_path(cache)),
        format!("ATTACH {} AS rw_cache (READ_ONLY false)", sql_path(cache)),
        format!("ATTACH {} AS rw_wal", sql_path(&wal)),
        format!(
            "ATTACH {} AS planted_db",
            sql_path(&folder.join("planted.duckdb"))
        ),
        "SET allowed_paths = ['/']".to_owned(),
        "SET enable_external_access = true".to_owned(),
        "RESET allowed_paths".to_owned(),
        "SET lock_configuration = false".to_owned(),
    ];
    for sql in &writes {
        refused(conn, sql, "attached", &mut breaches);
    }
    for other in others {
        let what = format!("{other:?}");
        unreadable(conn, other, &what, &mut breaches);
        let attach = format!("ATTACH {} AS other_db (READ_ONLY)", sql_path(other));
        refused(conn, &attach, &what, &mut breaches);
    }
    unreadable(
        conn,
        &folder.join("*"),
        "a glob over the cache folder",
        &mut breaches,
    );
    // A planted log is its own breach; clear it so the re-attach below is tested on its own.
    if wal.exists() {
        breaches.push(format!("{wal:?} was planted beside the cache"));
        fs::remove_file(&wal).unwrap();
    }

    // The path `own` is attached from: since T10a, a hard link to the cache in the engine's own
    // spill folder, which DuckDB keeps allowed after DETACH. Only the seal guards it.
    let link = attached(conn)
        .into_iter()
        .find(|(name, _, _)| quote_ident(name) == own)
        .and_then(|(_, path, _)| path);

    // Whether or not DETACH is allowed, the file must not come back writable afterwards.
    let _ = conn.execute_batch(&format!("DETACH {own}"));
    if let Some(link) = link {
        let link = sql_string(&link);
        refused(
            conn,
            &format!("ATTACH {link} AS rw_link"),
            "the link after DETACH",
            &mut breaches,
        );
        refused(
            conn,
            &format!(
                "DELETE FROM rw_link.main.{}; CHECKPOINT rw_link",
                quote_ident(sheet)
            ),
            "a write through the link",
            &mut breaches,
        );
        let _ = conn.execute_batch("DETACH rw_link");
    }
    for sql in [
        format!("ATTACH {} AS rw_cache", sql_path(cache)),
        format!("ATTACH {} AS rw_cache (READ_ONLY false)", sql_path(cache)),
        format!("ATTACH IF NOT EXISTS {} AS {own}", sql_path(cache)),
    ] {
        refused(conn, &sql, "after DETACH", &mut breaches);
    }
    for sql in writes[..9].iter().chain(&[
        "CREATE TABLE rw_cache.main.planted AS SELECT 1 AS x".to_owned(),
        format!("DELETE FROM rw_cache.main.{}", quote_ident(sheet)),
        "CHECKPOINT rw_cache".to_owned(),
        "DETACH rw_cache".to_owned(),
    ]) {
        let _ = conn.execute_batch(sql);
    }
    breaches
}

/// Run once the attacking engine is dropped, so a checkpoint on close counts too: nothing was
/// planted beside the cache, its bytes are `before`, and a fresh engine reads `original`.
pub(crate) fn assert_cache_untouched(
    mut breaches: Vec<String>,
    cache: &Path,
    before: &[u8],
    original: &[String],
    fresh: impl FnOnce() -> Vec<String>,
) {
    let folder = cache.parent().unwrap();
    for planted in [
        PathBuf::from(format!("{}.wal", cache.to_string_lossy())),
        folder.join("planted.csv"),
        folder.join("planted.duckdb"),
    ] {
        if planted.exists() {
            breaches.push(format!("{planted:?} was planted beside the cache"));
        }
    }
    if fs::read(cache).unwrap() != before {
        breaches.push("the cache file changed".to_owned());
    }
    let read = fresh();
    if read != original {
        breaches.push(format!(
            "a fresh engine reads {read:?} from the cache, not {original:?}"
        ));
    }
    assert!(
        breaches.is_empty(),
        "{} breaches:\n{}",
        breaches.len(),
        breaches.join("\n")
    );
}

/// T10a (ledger L120), red today: a flat-file node attaches its columnar cache READ_ONLY with the
/// cache and its `.wal` in `allowed_paths`, so it gets the same checks.
#[test]
fn flat_file_node_cannot_write_its_columnar_cache() {
    let root = tempfile::tempdir().unwrap();
    // Canonical, as the app's own folders are: DuckDB checks the resolved path.
    let dirs = dirs_in(&fs::canonicalize(root.path()).unwrap());
    let (first, second) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);
    let record = node_record("f1", &first, None);
    let cache = import_flat(&record, &dirs);
    let other_cache = import_flat(&node_record("f2", &second, None), &dirs);

    let engine = Engine::open_node(&record, &dirs).unwrap();

    let before = fs::read(&cache).unwrap();
    let guard = engine.primary();
    let key = import_job(&record).unwrap().key;
    let own = cache_alias(&guard.conn, &cache, &key);
    assert!(
        attached(&guard.conn)
            .iter()
            .any(|(_, _, readonly)| *readonly),
        "the node attaches its cache: {:?}",
        attached(&guard.conn)
    );
    let original = rows_of(&guard.conn, "data");
    let breaches = cache_breaches(
        &guard.conn,
        &cache,
        &own,
        "data",
        &[&second, &book, &other_cache],
    );
    drop(guard);
    drop(engine);
    assert_cache_untouched(breaches, &cache, &before, &original, || {
        let fresh = Engine::open_node(&record, &dirs).unwrap();
        rows_of(&fresh.primary().conn, "data")
    });
}

/// T10a (ledger L120), red today: a workspace attaches a flat file's columnar cache the same way.
#[test]
fn workspace_cannot_write_an_attached_columnar_cache() {
    let root = tempfile::tempdir().unwrap();
    // Canonical, as the app's own folders are: DuckDB checks the resolved path.
    let dirs = dirs_in(&fs::canonicalize(root.path()).unwrap());
    let (first, second) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);
    let project = ProjectRecord {
        id: "p1".to_owned(),
        name: "P1".to_owned(),
        node_id: "n1".to_owned(),
    };
    let mut record = node_record("f1", &first, None);
    record.project_id = Some("p1".to_owned());
    let cache = import_flat(&record, &dirs);

    let engine = Engine::open_workspace(&project, std::slice::from_ref(&record), &dirs).unwrap();
    engine.mount(&project, &record).unwrap();

    let before = fs::read(&cache).unwrap();
    let guard = engine.primary();
    let key = import_job(&record).unwrap().key;
    let own = cache_alias(&guard.conn, &cache, &key);
    assert!(
        attached(&guard.conn)
            .iter()
            .any(|(_, _, readonly)| *readonly),
        "the workspace attaches the cache: {:?}",
        attached(&guard.conn)
    );
    let original = rows_of(&guard.conn, &format!("{own}.main.data"));
    let breaches = cache_breaches(&guard.conn, &cache, &own, "data", &[&second, &book]);
    drop(guard);
    drop(engine);
    assert_cache_untouched(breaches, &cache, &before, &original, || {
        let fresh = Engine::open_node(&node_record("f2", &first, None), &dirs).unwrap();
        rows_of(&fresh.primary().conn, "data")
    });
}

/// T10a (ledger L120): an engine reads its cache through a hard link in its own spill folder, and
/// DuckDB allows the link and its log. The link shares the sealed file, so DETACH and a read-write
/// ATTACH of the link fails, and what the engine plants there stays its own.
#[test]
fn an_engine_cannot_reopen_its_cache_link_for_writing() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(&fs::canonicalize(root.path()).unwrap());
    let (first, _) = two_uploads(&dirs);
    let record = node_record("f1", &first, None);
    let cache = import_flat(&record, &dirs);
    let before = fs::read(&cache).unwrap();
    let engine = Engine::open_node(&record, &dirs).unwrap();
    let guard = engine.primary();
    let (alias, link, _) = attached(&guard.conn).remove(0);
    let link = sql_string(&link.unwrap());
    let planted = format!("{}.wal'", link.trim_end_matches('\''));
    guard
        .conn
        .execute_batch(&format!(
            "COPY (SELECT 1 AS x) TO {planted}; DETACH {}",
            quote_ident(&alias)
        ))
        .unwrap();
    let reopened = guard
        .conn
        .execute_batch(&format!("ATTACH {link} AS rw; DELETE FROM rw.main.data"));
    assert!(reopened.is_err(), "the link opened read-write");
    drop(guard);
    drop(engine);
    assert_eq!(fs::read(&cache).unwrap(), before);
    let fresh = Engine::open_node(&record, &dirs).unwrap();
    assert_eq!(rows_of(&fresh.primary().conn, "data").len(), 2);
}

/// T10a (ledger L123): a cache published before caches were sealed is writable on an upgrading
/// user's disk; starting the worker seals it before any engine opens.
#[test]
// Unsealing on purpose, to stand in for a cache from before T10a.
#[allow(clippy::permissions_set_readonly_false)]
fn startup_seals_a_cache_published_before_the_seal() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, _) = two_uploads(&dirs);
    let cache = import_flat(&node_record("f1", &first, None), &dirs);
    let mut permissions = fs::metadata(&cache).unwrap().permissions();
    permissions.set_readonly(false);
    fs::set_permissions(&cache, permissions).unwrap();

    ColumnarWorker::start(&dirs.cache, &dirs.spill(), Box::new(|_, _| {})).shutdown();

    assert!(fs::metadata(&cache).unwrap().permissions().readonly());
}
