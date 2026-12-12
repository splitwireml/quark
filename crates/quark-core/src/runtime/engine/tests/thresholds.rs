//! SPL-22 T3 (ledger L85 Q4): the nodes and the workspace read 1000 keys exactly after lockdown.

use super::lockdown::{database_upload, node_record, setting, two_uploads, workbook_upload};
use super::*;
use crate::runtime::registry::ProjectRecord;

/// SPL-22 T3 (L85 Q4): every flat-file, workbook and database node reads 1000 keys exactly, once
/// locked down.
#[test]
fn nodes_set_the_dynamic_or_filter_threshold_to_1000_after_lockdown() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs_in(root.path());
    let (first, _) = two_uploads(&dirs);
    let book = workbook_upload(&dirs);
    let database = database_upload(&dirs);
    let nodes = [
        (
            "flat file",
            Engine::open_node(&node_record("s1", &first, None), &dirs).unwrap(),
        ),
        (
            "workbook",
            Engine::open_node(&node_record("w1", &book, Some(&["Sales"])), &dirs).unwrap(),
        ),
        (
            "database",
            Engine::open_node(&node_record("d1", &database, None), &dirs).unwrap(),
        ),
    ];
    for (what, engine) in &nodes {
        let guard = engine.primary();
        assert_eq!(setting(&guard.conn, "lock_configuration"), "true", "{what}");
        assert_eq!(
            setting(&guard.conn, "dynamic_or_filter_threshold"),
            "1000",
            "{what}"
        );
    }
}

/// SPL-22 T3 (L85 Q4): a project workspace, the mount of every source, reads 1000 keys exactly,
/// once locked down.
#[test]
fn workspace_sets_the_dynamic_or_filter_threshold_to_1000_after_lockdown() {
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

    let guard = engine.primary();
    assert_eq!(setting(&guard.conn, "lock_configuration"), "true");
    assert_eq!(setting(&guard.conn, "dynamic_or_filter_threshold"), "1000");
}
