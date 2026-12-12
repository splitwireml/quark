//! Unit tests for resolving a request to its target relation.

use super::*;
use duckdb::Connection;

#[test]
fn filtered_unsorted_tables_without_a_cache_keep_the_plain_path() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE t AS SELECT 1 AS id")
        .unwrap();
    let target = Target::Dataset(crate::shared::ids::dataset_id("main", "t"));

    assert!(
        resolve_query(&conn, &target, false, false, true)
            .unwrap()
            .rowid_table
            .is_none()
    );
    assert!(
        resolve_query(&conn, &target, false, true, true)
            .unwrap()
            .rowid_table
            .is_some()
    );
}

#[test]
fn parser_errors_while_describing_say_select_only() {
    let conn = Connection::open_in_memory().unwrap();

    let parser = describe(&conn, "query(?)", &[&"selec 1"]).unwrap_err();
    let other = describe(&conn, "query(?)", &[&"select * from missing"]).unwrap_err();

    assert_eq!(
        describe_error(parser).detail(),
        "SQL accepts only one read-only SELECT query"
    );
    assert!(
        describe_error(other)
            .detail()
            .starts_with("Invalid SQL query: ")
    );
}
