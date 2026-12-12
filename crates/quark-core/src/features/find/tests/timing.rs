//! Explicit Find timing probe against a search without a counter on one million rows.

use super::{CellSearch, Connection, Engine, EngineKind, search, source_for};

#[test]
#[ignore = "L81 timing probe: run explicitly with --ignored --nocapture"]
fn find_count_cost_on_one_million_rows_ten_columns() {
    let conn = Connection::open_in_memory().unwrap();
    let columns: Vec<String> = (0..10).map(|i| format!("c{i}")).collect();
    let fields = columns
        .iter()
        .map(|name| {
            format!("CASE WHEN i % 100000 = 0 THEN 'needle' ELSE '{name}_cell_' || i END AS {name}")
        })
        .collect::<Vec<_>>()
        .join(", ");
    conn.execute_batch(&format!(
        "CREATE TABLE bench AS SELECT {fields} FROM range(1000000) r(i)"
    ))
    .unwrap();
    let engine = Engine::new(
        EngineKind::Node {
            node_id: "bench".to_owned(),
        },
        conn,
    )
    .unwrap();
    engine.read(None, |conn| {
        let used = engine.numbered().touch("SELECT * FROM bench", columns.iter().map(String::as_str));
        let source = source_for(&engine, conn, &used, "SELECT * FROM bench").unwrap();
        for (term, row, expected) in [("needle", 0, 100), ("cell", 1, 9_999_900)] {
            let request = CellSearch { columns: columns.clone(), ..search("SELECT * FROM bench", term, &[]) };
            let row_key = crate::shared::sql::quote_ident(&used.row_key);
            let parts: Vec<_> = columns.iter().enumerate().map(|(i, name)| format!(
                "SELECT {row_key} AS r, {i} AS c, CAST({name} AS VARCHAR) AS value FROM {} WHERE contains(lower(CAST({name} AS VARCHAR)), lower(?))", used.table
            )).collect();
            let baseline = format!("SELECT r, c, value FROM ({}) ORDER BY CASE WHEN (r, c) > (-1, -1) THEN 0 ELSE 1 END, r, c LIMIT 1", parts.join(" UNION ALL "));
            let terms = vec![serde_json::Value::String(term.to_owned()); columns.len()];
            let mut elapsed = Vec::new();
            let mut baseline_elapsed = Vec::new();
            for _ in 0..5 {
                let start = std::time::Instant::now();
                let first: (i64, i64) = conn.query_row(&baseline, crate::relation::params::bind(&terms), |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
                baseline_elapsed.push(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(first, (row, 0));
                let start = std::time::Instant::now();
                let response = super::super::service::search_source(conn, &request, &used, &source).unwrap();
                elapsed.push(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!((response.total, response.found.unwrap().ordinal), (expected, 1));
            }
            let added: Vec<_> = elapsed.iter().zip(&baseline_elapsed).map(|(counted, plain)| counted - plain).collect();
            println!("L81 combined search {term}: {elapsed:?} ms; baseline={baseline_elapsed:?} ms; added={added:?} ms; total={expected}; 1M rows x 10 VARCHAR columns");
        }
    }).unwrap();
}
