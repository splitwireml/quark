//! Grouped and one-to-many SQL sorts agree across direct pages, result tables, Find and CSV.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use duckdb::Connection;
use quark_core::features::exports::model::{ExportFormat, ExportSheet, JsonLayout};
use quark_core::features::exports::service::{prepare_sheet, write_export};
use quark_core::features::find::model::{CellSearch, SearchDirection};
use quark_core::features::find::service::find_cell;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::builder::build_query;
use quark_core::relation::describe::describe;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::cache::results::ResultAction;
use quark_core::runtime::cache::stats::stats_key;
use quark_core::runtime::engine::{Engine, EngineKind};
use serde_json::{Value, json};

fn engine() -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE t AS SELECT i AS id, (hash(i)%100)::INTEGER AS price,
         'r'||i::VARCHAR||'x' AS tag FROM range(500000) r(i);
         CREATE TABLE copies AS SELECT i%16 AS key, i//16 AS copy FROM range(32) r(i)",
    )
    .unwrap();
    Engine::new(
        EngineKind::Node {
            node_id: "ties".into(),
        },
        conn,
    )
    .unwrap()
}

fn request() -> QueryRequest {
    serde_json::from_value(json!({
        "page": 501, "page_size": 100,
        "sorts": [{"column": "price", "direction": "desc"}]
    }))
    .unwrap()
}

fn page(engine: &Engine, sql: &str) -> Value {
    let body = engine
        .read(None, |conn| {
            run_page(
                engine,
                conn,
                &Target::Sql(sql.into()),
                &request(),
                Format::Json,
            )
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected JSON")
    };
    body
}

fn records(body: &Value) -> Vec<(i64, String)> {
    body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["id"].as_i64().unwrap(),
                row["tag"].as_str().unwrap().into(),
            )
        })
        .collect()
}

fn assert_consistent(sql: &str, total: usize) {
    let mut previous = None;
    for _ in 0..5 {
        let engine = engine();
        let direct = page(&engine, sql);
        let rows = records(&direct);
        assert_eq!(direct["total_rows"], total);
        let expected: Vec<(i64, String)> = engine.read(None, |conn| {
            let mut statement = conn.prepare(&format!(
                "SELECT id, tag FROM ({sql}) ORDER BY price DESC, id ASC, price ASC, tag ASC LIMIT 100 OFFSET 50000"
            )).unwrap();
            statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .unwrap().map(Result::unwrap).collect()
        }).unwrap();
        assert_eq!(rows, expected, "all output columns must break ties");
        if let Some(previous) = &previous {
            assert_eq!(&rows, previous, "fresh engines must agree");
        }
        previous = Some(rows.clone());

        let display = direct["sql"].as_str().unwrap();
        assert!(display.ends_with(
            "ORDER BY \"price\" DESC, \"id\" ASC, \"price\" ASC, \"tag\" COLLATE \"binary\" ASC"
        ));
        assert!(!display.contains("row_number()"));
        let key = engine
            .read(None, |conn| {
                let columns = describe(conn, "query(?)", &[&sql]).unwrap();
                let built =
                    build_query("query(?)", &format!("({sql})"), &columns, &request()).unwrap();
                stats_key(&built.ordered, &[json!(sql)])
            })
            .unwrap();
        assert_eq!(records(&page(&engine, sql)), rows);
        let deadline = Instant::now() + Duration::from_secs(30);
        while !matches!(
            engine.results().note_request(&key),
            ResultAction::ServeFrom(_)
        ) {
            assert!(
                Instant::now() < deadline,
                "result table did not become ready"
            );
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            records(&page(&engine, sql)),
            rows,
            "result table must agree"
        );

        for index in [0, 37, 99] {
            let search = CellSearch {
                sql: display.into(),
                term: rows[index].1.clone(),
                columns: vec!["tag".into()],
                after_row: -1,
                after_column: -1,
                direction: SearchDirection::Next,
            };
            let found = engine
                .read(None, |conn| find_cell(&engine, conn, &search))
                .unwrap()
                .unwrap()
                .found
                .unwrap();
            assert_eq!(found.row, 50000 + i64::try_from(index).unwrap());
        }
        let sheet = ExportSheet {
            node_id: "ties".into(),
            name: "Sorted".into(),
            sql: display.into(),
        };
        let prepared = engine
            .read(None, |conn| prepare_sheet(conn, &sheet))
            .unwrap()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = write_export(
            ExportFormat::Csv,
            JsonLayout::default(),
            &[(Arc::new(engine), prepared)],
            dir.path(),
        )
        .unwrap();
        let csv = std::fs::read_to_string(file.path()).unwrap();
        assert_eq!(csv.lines().count() - 1, total);
        let exported: Vec<(i64, String)> = csv
            .lines()
            .skip(50001)
            .take(100)
            .map(|line| {
                let cells: Vec<_> = line.split(',').collect();
                (cells[0].parse().unwrap(), cells[2].into())
            })
            .collect();
        assert_eq!(exported, rows, "CSV must agree with the page");
    }
}

#[test]
fn grouped_sql_sort_agrees_across_pages_find_and_export() {
    assert_consistent(
        "SELECT id, price, min(tag) AS tag FROM t GROUP BY id, price",
        500000,
    );
}

#[test]
fn one_to_many_sql_sort_agrees_across_pages_find_and_export() {
    assert_consistent(
        "SELECT t.id, t.price, t.tag||'-'||c.copy::VARCHAR AS tag
        FROM t JOIN copies c ON t.id%16=c.key",
        1000000,
    );
}
