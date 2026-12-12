//! Bounded kept-row probes count every row and retain at most 101 rowids.

use super::*;

#[test]
fn kept_probe_bounds_rowids_but_counts_the_whole_relation() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE ids AS SELECT i AS pos FROM range(150000) r(i)")
        .unwrap();
    for total in [0, 100, 101, 150000] {
        let (count, rows) = probe_kept_rows(
            &conn,
            "SELECT pos FROM ids WHERE pos < ?",
            "pos",
            &[Value::from(total)],
        )
        .unwrap();
        assert_eq!(count, total as u64);
        let mut statement = conn.prepare(&rows).unwrap();
        let positions = statement
            .query_map([], |row| row.get::<_, i64>(0))
            .unwrap()
            .collect::<duckdb::Result<Vec<_>>>()
            .unwrap();
        assert_eq!(
            positions,
            (0..i64::from(total.min(101))).collect::<Vec<_>>()
        );
    }
}
