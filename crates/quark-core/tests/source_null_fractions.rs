//! Rowid-route pages skip NULL-free source columns (SPL-24 T1, plan R1).
// A sorted, undeduped page over a cached target reads the cached source stats, so its null-fraction
// query measures only the columns the source has NULLs in; the rest are 0.0 without a scan. The
// fixture's NULLs are a function of `id`, so the expected fractions over `id < 800` are exact.
// DuckDB's QueryLog captures the SQL the engine sends, which shows which columns were measured.
#![allow(clippy::unwrap_used)]

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;
use serde_json::{Value, json};

/// A cached View `main.t` of 1,000 rows: `id` and `k` have no NULLs, `n` is NULL when id % 4 = 0,
/// and `price` (id % 10) is 0 in one row in ten. The QueryLog records every query from here on.
fn engine() -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        r#"
        ATTACH ':memory:' AS "cache_0123456789abcdef";
        CREATE TABLE "cache_0123456789abcdef".main.data AS
            SELECT i AS id, i % 7 AS k, CASE WHEN i % 4 = 0 THEN NULL ELSE i END AS n,
                   i % 10 AS price
            FROM range(1000) r(i);
        CREATE VIEW main.t AS SELECT * FROM "cache_0123456789abcdef".main.data;
        COMMENT ON VIEW main.t IS 'quark:columnar:"cache_0123456789abcdef".main.data';
        CALL enable_logging('QueryLog');
        "#,
    )
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "source-stats".into(),
    };
    Engine::new(kind, conn).unwrap()
}

/// Page 1 of `id < 800`, sorted by `id` descending, not deduped.
fn sorted() -> QueryRequest {
    serde_json::from_value(json!({
        "page": 1,
        "filters": [{"column": "id", "operator": "<", "value": 800}],
        "sorts": [{"column": "id", "direction": "desc"}],
    }))
    .unwrap()
}

fn page(engine: &Engine, target: &Target) -> Value {
    let body = engine
        .read(None, |conn| {
            run_page(engine, conn, target, &sorted(), Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected JSON")
    };
    assert_eq!(body["total_rows"], 800, "{target:?}");
    assert_eq!(body["rows"][0]["id"], 799, "{target:?}");
    body
}

fn fraction(body: &Value, name: &str) -> f64 {
    body["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == name)
        .unwrap()["null_fraction"]
        .as_f64()
        .unwrap()
}

/// Every SQL statement recorded by DuckDB for this engine.
fn logged_queries(engine: &Engine) -> Vec<String> {
    engine
        .read(None, |conn| {
            let mut statement = conn
                .prepare("SELECT message FROM duckdb_logs WHERE type = 'QueryLog'")
                .unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .map(Result::unwrap)
                .collect::<Vec<_>>()
        })
        .unwrap()
}

fn measuring_queries(engine: &Engine) -> Vec<String> {
    logged_queries(engine)
        .into_iter()
        .filter(|sql| sql.contains("IS NULL THEN 1.0"))
        .collect()
}

fn source_profile_count(engine: &Engine) -> usize {
    logged_queries(engine)
        .iter()
        .filter(|sql| sql.starts_with("SELECT count(*), count("))
        .count()
}

fn measures(queries: &[String], column: &str) -> bool {
    let needle = format!("\"{column}\" IS NULL THEN 1.0");
    queries.iter().any(|sql| sql.contains(&needle))
}

#[test]
fn sorted_page_reports_source_fractions_and_measures_only_nullable_columns() {
    for target in [
        Target::Dataset(dataset_id("main", "t")),
        Target::Sql("SELECT * FROM main.t".into()),
    ] {
        let engine = engine();
        let body = page(&engine, &target);
        // Today's values: 200 of the 800 kept rows have a NULL `n`; nothing else is NULL.
        assert_eq!(fraction(&body, "n"), 0.25, "{target:?}");
        for name in ["id", "k", "price"] {
            assert_eq!(fraction(&body, name), 0.0, "{name} {target:?}");
        }
        let queries = measuring_queries(&engine);
        assert!(measures(&queries, "n"), "{target:?}: {queries:?}");
        for name in ["id", "k", "price"] {
            assert!(
                !measures(&queries, name),
                "{target:?}: NULL-free {name} was measured: {queries:?}"
            );
        }
    }
}

#[test]
fn view_that_redefines_a_column_under_its_name_still_measures_it() {
    let engine = engine();
    let target = Target::Sql(
        "SELECT id, k, n, NULLIF(price, 0) AS price FROM (SELECT * FROM main.t) AS mutation_source"
            .into(),
    );
    let body = page(&engine, &target);
    assert_eq!(source_profile_count(&engine), 1);
    // 80 of the 800 kept rows have price 0, which the View turns into NULL.
    assert!((fraction(&body, "price") - 0.1).abs() < 1e-12, "{body}");
    assert_eq!(fraction(&body, "n"), 0.25);
    assert_eq!(fraction(&body, "id"), 0.0);
    let queries = measuring_queries(&engine);
    assert!(measures(&queries, "price"), "{queries:?}");
}

#[test]
fn different_filters_reuse_one_source_profile() {
    for target in [
        Target::Dataset(dataset_id("main", "t")),
        Target::Sql("SELECT * FROM main.t".into()),
    ] {
        let engine = engine();
        page(&engine, &target);
        assert_eq!(source_profile_count(&engine), 1, "{target:?}");
        let request = serde_json::from_value(json!({
            "page": 1,
            "filters": [{"column": "id", "operator": "<", "value": 400}],
            "sorts": [{"column": "id", "direction": "desc"}],
        }))
        .unwrap();
        let body = engine
            .read(None, |conn| {
                run_page(&engine, conn, &target, &request, Format::Json)
            })
            .unwrap()
            .unwrap();
        let PageBody::Json(body) = body else {
            panic!("expected JSON")
        };
        assert_eq!(body["total_rows"], 400, "{target:?}");
        assert_eq!(fraction(&body, "n"), 0.25, "{target:?}");
        assert_eq!(source_profile_count(&engine), 1, "{target:?}");
    }
}
