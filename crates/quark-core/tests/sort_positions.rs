//! Physical and fallback sort positions preserve user columns and agree with the reported SQL.
#![allow(clippy::unwrap_used)]

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;
use serde_json::{Value, json};

fn engine(shadow_rowid: bool) -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    let shadow = if shadow_rowid { ", 0 AS rowid" } else { "" };
    conn.execute_batch(&format!(
        "CREATE TABLE t AS SELECT 300000-i AS id, (hash(i)%50)::INTEGER AS price,
         i%3 AS secondary, i AS __QUARK_POSITION, -i AS __quark_position_{shadow}
         FROM range(300000) r(i);
         DELETE FROM t WHERE id=299999"
    ))
    .unwrap();
    Engine::new(
        EngineKind::Node {
            node_id: "positions".to_owned(),
        },
        conn,
    )
    .unwrap()
}

fn request() -> QueryRequest {
    serde_json::from_value(json!({
        "page": 101, "page_size": 100,
        "filters": [{"column": "id", "operator": ">", "value": 10}],
        "sorts": [{"column": "price", "direction": "desc"},
                  {"column": "secondary", "direction": "asc"}],
    }))
    .unwrap()
}

fn page(engine: &Engine, target: &Target) -> Value {
    let body = engine
        .read(None, |conn| {
            run_page(engine, conn, target, &request(), Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected JSON")
    };
    body
}

#[test]
fn dataset_sort_uses_physical_positions_and_preserves_colliding_columns() {
    let engine = engine(false);
    let target = Target::Dataset(dataset_id("main", "t"));
    let body = page(&engine, &target);
    let ids: Vec<i64> = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_i64().unwrap())
        .collect();
    let expected: Vec<i64> = engine
        .read(None, |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT id FROM t WHERE id > 10 ORDER BY price DESC, secondary ASC, rowid ASC LIMIT 100 OFFSET 10000"
                )
                .unwrap();
            statement
                .query_map([], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        })
        .unwrap();
    assert_eq!(ids, expected);
    for row in body["rows"].as_array().unwrap() {
        assert_eq!(row.as_object().unwrap().len(), 5);
        assert_eq!(
            row["__QUARK_POSITION"].as_i64().unwrap(),
            300000 - row["id"].as_i64().unwrap()
        );
        assert_eq!(
            row["__quark_position_"].as_i64().unwrap(),
            -row["__QUARK_POSITION"].as_i64().unwrap()
        );
    }
    let sql = body["sql"].as_str().unwrap();
    let displayed: Vec<i64> = engine
        .read(None, |conn| {
            let mut statement = conn
                .prepare(&format!("SELECT id FROM ({sql}) LIMIT 100 OFFSET 10000"))
                .unwrap();
            statement
                .query_map([], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        })
        .unwrap();
    assert_eq!(ids, displayed);
    assert_eq!(page(&engine, &target)["rows"], body["rows"]);
}

#[test]
fn dataset_sort_with_a_user_rowid_uses_the_fallback_position() {
    let engine = engine(true);
    let dataset = page(&engine, &Target::Dataset(dataset_id("main", "t")));
    let sql = page(&engine, &Target::Sql("SELECT * FROM t".to_owned()));
    assert_eq!(dataset["rows"], sql["rows"]);
    assert_eq!(dataset["rows"].as_array().unwrap().len(), 100);
    for row in dataset["rows"].as_array().unwrap() {
        assert_eq!(row["rowid"], 0);
        assert_eq!(row.as_object().unwrap().len(), 6);
    }
}
