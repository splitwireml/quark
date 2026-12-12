//! SPL-24 T10b: an engine reads an upload through a private link to the same sealed file.
// The seal tests attack the upload's own path, which no allowlist names any more. The link in
// the engine's links folder is allowed, and it shares the upload's inode, so only the seal
// (`files::seal` in `register_upload`) stops a write through it. This test pins that seal.

use super::seal::{
    arrive, assert_no_breaches, canonical_root, check_upload, database_bytes, node_rows, source,
};
use crate::runtime::engine::tests::cache_seal::attached;
use crate::runtime::state::fixtures::*;
use crate::shared::sql::{quote_ident, sql_string};
use duckdb::Connection;
use std::fs;
use std::path::Path;

/// Every in-place write through `link` that succeeded: a COPY that skips the temporary file (one
/// that uses it renames over the link's name, so the upload's inode is untouched). A read-write
/// reopen after DETACH is tried too, but judged by the bytes: DuckDB attaches a CSV as an empty
/// catalog that never touches the file.
fn link_breaches(conn: &Connection, link: &Path) -> Vec<String> {
    let path = sql_string(&link.to_string_lossy());
    for (name, attached_path, _) in attached(conn) {
        if attached_path.as_deref().map(Path::new) == Some(link) {
            conn.execute_batch(&format!("DETACH {}", quote_ident(&name)))
                .unwrap();
        }
    }
    [
        (
            true,
            format!(
                "COPY (SELECT 666 AS a) TO {path} (FORMAT csv, HEADER true, USE_TMP_FILE false)"
            ),
        ),
        (
            false,
            format!(
                "ATTACH {path} AS rw_link (READ_ONLY false); \
             CREATE TABLE rw_link.main.planted AS SELECT 666 AS a; CHECKPOINT rw_link"
            ),
        ),
    ]
    .into_iter()
    .filter(|(counted, sql)| {
        let written = conn.execute_batch(sql).is_ok();
        let _ = conn.execute_batch("DETACH DATABASE IF EXISTS rw_link");
        written && *counted
    })
    .map(|(_, sql)| format!("`{sql}` succeeded"))
    .collect()
}

/// T10b: a node scanning a CSV upload, and a workspace that attached an uploaded database, can't
/// write the upload through their links.
#[test]
fn an_engine_cannot_rewrite_an_upload_through_its_link() {
    let (_temp, root) = canonical_root();
    let state = started(&root, &[], &[project("p")]);
    let db = arrive(
        &state,
        Some("p"),
        "d1",
        "facts.duckdb",
        &database_bytes(&root),
    );
    let csv = arrive(&state, None, "n1", "first.csv", b"a\n1\n2\n");
    project_views(&state, "p").unwrap();
    let mut breaches = Vec::new();
    for (id, engine_id, upload, relation) in [
        ("d1", "project_p", &db, "items"),
        ("n1", "n1", &csv, "first"),
    ] {
        let (record, before) = (source(&state, id), fs::read(upload).unwrap());
        let original = node_rows(&state, &record, relation);
        let engine = state.engine_for_node(engine_id).unwrap();
        let links = engine.spill.as_ref().unwrap().links();
        let link = links.join(upload.file_name().unwrap());
        assert!(link.is_file(), "the engine reads {link:?}");
        breaches.extend(link_breaches(&engine.primary().conn, &link));
        drop(engine);
        state.catalog().engines.clear();
        check_upload(&mut breaches, &state, &record, &before, relation, &original);
    }
    assert_no_breaches(&breaches);
}
