//! Collated SQL text keeps the user's sort and a binary final tie-break (SPL21-R3).
#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::builder::build_query;
use quark_core::relation::describe::describe;
use quark_core::relation::request::{Direction, QueryRequest, Sort};
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};

#[test]
fn collated_sql_sort_agrees_across_fresh_engines_and_display_slice() {
    for collated in [false, true] {
        let mut pages = HashSet::new();
        for _ in 0..5 {
            let conn = Connection::open_in_memory().unwrap();
            let engine = Engine::new(
                EngineKind::Node {
                    node_id: "collated".into(),
                },
                conn,
            )
            .unwrap();
            let collation = if collated { "COLLATE nocase" } else { "" };
            let target = Target::Sql(format!(
                "SELECT translate(lpad(to_base(i,2),19,'0'),'01','aA') {collation} AS label,
                 1 AS price FROM range(500000) r(i) GROUP BY i"
            ));
            let request = QueryRequest {
                page: 501,
                page_size: 100,
                sorts: vec![Sort {
                    column: "price".into(),
                    direction: Direction::Desc,
                }],
                ..QueryRequest::default()
            };
            let body = engine
                .read(None, |conn| {
                    run_page(&engine, conn, &target, &request, Format::Json)
                })
                .unwrap()
                .unwrap();
            let PageBody::Json(body) = body else {
                panic!("expected JSON")
            };
            let labels: Vec<String> = body["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["label"].as_str().unwrap().to_owned())
                .collect();
            let display = body["sql"].as_str().unwrap();
            let all: Vec<String> = engine
                .read(None, |conn| {
                    let mut statement = conn.prepare(display).unwrap();
                    statement
                        .query_map([], |row| row.get(0))
                        .unwrap()
                        .map(Result::unwrap)
                        .collect()
                })
                .unwrap();
            assert_eq!(all.len(), 500000);
            assert_eq!(
                labels,
                all[50000..50100],
                "collated={collated}: display slice"
            );
            pages.insert(labels);
        }
        assert_eq!(
            pages.len(),
            1,
            "collated={collated}: fresh engines must agree"
        );
    }
}

#[test]
fn binary_tie_break_preserves_user_collation_and_non_text_types() {
    let conn = Connection::open_in_memory().unwrap();
    let sql = "SELECT label COLLATE nocase AS label, [1] AS items, 1 AS price
               FROM (VALUES ('a'), ('B'), ('b'), ('A'), (NULL)) t(label)";
    let source = format!("({sql})");
    let columns = describe(&conn, &source, &[]).unwrap();
    let request = QueryRequest {
        sorts: vec![Sort {
            column: "label".into(),
            direction: Direction::Desc,
        }],
        ..QueryRequest::default()
    };
    let built = build_query(&source, &source, &columns, &request).unwrap();
    assert_eq!(built.ordered, built.display);
    let mut statement = conn.prepare(&built.ordered).unwrap();
    let labels: Vec<Option<String>> = statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        labels,
        [Some("B"), Some("b"), Some("A"), Some("a"), None].map(|label| label.map(str::to_owned))
    );
    assert!(built.ordered.ends_with(
        "ORDER BY \"label\" DESC, \"label\" COLLATE \"binary\" ASC, \"items\" ASC, \"price\" ASC"
    ));
}
