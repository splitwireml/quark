//! Sorting a prewarmed cache view preserves canonical count/null statistics and filter bindings.
#![allow(clippy::unwrap_used)]

use std::sync::atomic::Ordering;

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;
use serde_json::{Value, json};

fn assert_reuses_stats(sql: bool) {
    for filtered in [false, true] {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            r#"
            ATTACH ':memory:' AS "cache_0123456789abcdef";
            CREATE TABLE "cache_0123456789abcdef".main.data AS
                SELECT i AS a, CASE WHEN i%2=0 THEN NULL ELSE i END AS b FROM range(10) r(i);
            CREATE VIEW main.t AS SELECT * FROM "cache_0123456789abcdef".main.data;
            COMMENT ON VIEW main.t IS 'quark:columnar:"cache_0123456789abcdef".main.data';
        "#,
        )
        .unwrap();
        let engine = Engine::new(
            EngineKind::Node {
                node_id: "stats".into(),
            },
            conn,
        )
        .unwrap();
        let target = if sql {
            Target::Sql("SELECT * FROM main.t".into())
        } else {
            Target::Dataset(dataset_id("main", "t"))
        };
        let mut first: Option<Value> = None;
        for sorted in [false, true, true] {
            let request: QueryRequest = serde_json::from_value(json!({
                "filters": if filtered { json!([{"column": "a", "operator": ">", "value": 3}]) } else { json!([]) },
                "sorts": if sorted { json!([{"column": "a", "direction": "desc"}]) } else { json!([]) }
            })).unwrap();
            let body = engine
                .read(None, |conn| {
                    run_page(&engine, conn, &target, &request, Format::Json)
                })
                .unwrap()
                .unwrap();
            let PageBody::Json(body) = body else {
                panic!("expected JSON")
            };
            // Filtered pages now warm the source profile as well as their filtered stats.
            assert_eq!(
                engine.counters.count_queries.load(Ordering::Relaxed),
                if filtered { 2 } else { 1 }
            );
            assert_eq!(body["total_rows"], if filtered { 6 } else { 10 });
            assert_eq!(body["columns"][1]["null_fraction"], 0.5);
            if let Some(first) = &first {
                assert_eq!(body["columns"], first["columns"]);
                assert_eq!(body["total_rows"], first["total_rows"]);
                assert_eq!(body["rows"][0]["a"], 9);
            }
            first = Some(body);
        }
    }
}

#[test]
fn cached_dataset_sort_reuses_prewarmed_stats() {
    assert_reuses_stats(false);
}

#[test]
fn cached_sql_sort_reuses_prewarmed_stats() {
    assert_reuses_stats(true);
}
