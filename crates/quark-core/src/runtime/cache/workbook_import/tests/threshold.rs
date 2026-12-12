//! SPL-22 T3 (ledger L85 Q4): the workbook import's connection reads 1000 keys exactly.

use crate::runtime::cache::workbook_import::import_connection;

/// SPL-22 T3 (L85 Q4): the workbook import's connection reads 1000 keys exactly. The import
/// never locks its file down, so the test locks this connection down itself, as the node does.
#[test]
fn import_connection_sets_the_dynamic_or_filter_threshold_to_1000_after_lockdown() {
    let root = tempfile::tempdir().unwrap();
    let partial = root.path().join("book.partial.duckdb");
    let conn = import_connection(&partial, root.path()).unwrap();

    crate::runtime::dirs::lock_down_paths(&conn, &[]).unwrap();

    let threshold: i64 = conn
        .query_row(
            "SELECT current_setting('dynamic_or_filter_threshold')::BIGINT",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(threshold, 1000);
}
