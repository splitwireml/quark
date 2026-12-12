//! One quantile list per numeric column (SPL-24 T3, plan R3).
// The stats profile and the box chart each ask for p25, median and p75. Three `quantile_cont`
// calls keep three quantile states per column; one `quantile_cont(x, [0.25, 0.5, 0.75])` keeps one
// (stats 97 -> 67 ms, box chart 53.6 -> 42.1 ms, plan §1). The value tests compare both routes
// against three separate `quantile_cont` calls on the same engine, so they pass before and after
// the change; the route tests read the SQL DuckDB's QueryLog captured and fail until it lands.
#![allow(clippy::unwrap_used)]

use duckdb::Connection;
use quark_core::features::charts::model::VisualizeRequest;
use quark_core::features::charts::service::visualize;
use quark_core::features::stats::service::stats;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::rows::json_rows;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;
use serde_json::{Value, json};

/// The numeric columns of `main.t`, one per type and edge case.
const COLUMNS: [&str; 5] = ["i", "d", "x", "edge", "empty"];

/// `main.t`, 1,000 rows in groups `g` 0..3: `i` INTEGER, `d` DECIMAL(10,2) and `x` DOUBLE hold
/// ordinary values; `edge` DOUBLE mixes NaN, inf, -inf and NULL in with them, which `isfinite`
/// excludes; `empty` is all NULL. `main.one` is one row. The QueryLog records every query from here on.
fn engine() -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        r"
        CREATE TABLE main.t AS
            SELECT i % 4 AS g,
                   (hash(i) % 997)::INTEGER AS i,
                   ((hash(i + 1) % 100000) / 100.0)::DECIMAL(10, 2) AS d,
                   (hash(i + 2) % 1000003) / 7.0 AS x,
                   CASE i % 10 WHEN 0 THEN 'NaN'::DOUBLE WHEN 1 THEN 'inf'::DOUBLE
                               WHEN 2 THEN '-inf'::DOUBLE WHEN 3 THEN NULL
                               ELSE (hash(i + 3) % 5000) / 3.0 END AS edge,
                   NULL::DOUBLE AS empty
            FROM range(1000) r(i);
        CREATE TABLE main.one AS SELECT 0 AS g, 5 AS i, 2.50::DECIMAL(10, 2) AS d,
            0.125::DOUBLE AS x, 4.0::DOUBLE AS edge, NULL::DOUBLE AS empty;
        CALL enable_logging('QueryLog');
        ",
    )
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "quantiles".into(),
    };
    Engine::new(kind, conn).unwrap()
}

fn target(table: &str) -> Target {
    Target::Dataset(dataset_id("main", table))
}

fn profile(engine: &Engine, table: &str, column: &str) -> Value {
    let request = QueryRequest::default();
    engine
        .read(None, |conn| {
            stats(engine, conn, &target(table), &request, column)
        })
        .unwrap()
        .unwrap()
}

fn box_chart(engine: &Engine, table: &str, encodings: Value) -> Value {
    let request: VisualizeRequest =
        serde_json::from_value(json!({"spec": {"chart": "box", "encodings": encodings}})).unwrap();
    engine
        .read(None, |conn| {
            visualize(engine, conn, &target(table), &request)
        })
        .unwrap()
        .unwrap()
}

/// The rows of `sql`, as the routes render them.
fn rows(engine: &Engine, sql: &str) -> Vec<Vec<Value>> {
    engine
        .read(None, |conn| json_rows(conn, sql, &[]).unwrap().1)
        .unwrap()
}

/// p25, median and p75 of the finite values of `column`, from three separate `quantile_cont` calls.
fn separate(engine: &Engine, table: &str, column: &str) -> Vec<Value> {
    let finite = format!("FILTER (WHERE isfinite({column}::DOUBLE))");
    let sql = format!(
        "SELECT quantile_cont({column}, 0.25) {finite}, quantile_cont({column}, 0.5) {finite}, \
         quantile_cont({column}, 0.75) {finite} FROM main.{table}"
    );
    rows(engine, &sql).remove(0)
}

fn quartiles(body: &Value) -> Vec<Value> {
    vec![
        body["p25"].clone(),
        body["median"].clone(),
        body["p75"].clone(),
    ]
}

/// Every logged query that computes a quantile.
fn quantile_queries(engine: &Engine) -> Vec<String> {
    engine
        .read(None, |conn| {
            let mut statement = conn
                .prepare("SELECT message FROM duckdb_logs WHERE type = 'QueryLog'")
                .unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .map(Result::unwrap)
                .filter(|sql| sql.contains("quantile_cont"))
                .collect::<Vec<_>>()
        })
        .unwrap()
}

/// The query asks for its quartiles once, as one list.
fn asks_once_for_a_list(sql: &str) -> bool {
    sql.matches("quantile_cont(").count() == 1 && sql.contains("[0.25, 0.5, 0.75]")
}

#[test]
fn stats_quartiles_equal_three_separate_quantiles() {
    let engine = engine();
    for table in ["t", "one"] {
        for column in COLUMNS {
            let body = profile(&engine, table, column);
            assert_eq!(body["kind"], "numeric", "{table}.{column}");
            assert_eq!(
                quartiles(&body),
                separate(&engine, table, column),
                "{table}.{column}: {body}"
            );
        }
    }
    // The all-NULL column has no quartiles, and the one row is its own quartiles.
    assert_eq!(
        quartiles(&profile(&engine, "t", "empty")),
        vec![Value::Null; 3]
    );
    assert_eq!(
        quartiles(&profile(&engine, "one", "x")),
        vec![json!(0.125); 3]
    );
}

#[test]
fn box_quartiles_equal_three_separate_quantiles() {
    let engine = engine();
    // `empty` has no finite value, so the box chart has no group to compare.
    for table in ["t", "one"] {
        for column in ["i", "d", "x", "edge"] {
            let body = box_chart(&engine, table, json!({"value": column}));
            let groups = body["groups"].as_array().unwrap();
            assert_eq!(groups.len(), 1, "{table}.{column}: {body}");
            assert_eq!(
                quartiles(&groups[0]),
                separate(&engine, table, column),
                "{table}.{column}: {body}"
            );
        }
    }
    assert_eq!(
        box_chart(&engine, "t", json!({"value": "empty"}))["groups"],
        json!([])
    );
}

#[test]
fn grouped_box_quartiles_equal_three_separate_quantiles() {
    let engine = engine();
    for column in ["i", "d", "x", "edge"] {
        let body = box_chart(&engine, "t", json!({"value": column, "group": "g"}));
        let finite = format!("FILTER (WHERE isfinite({column}::DOUBLE))");
        let expected = rows(
            &engine,
            &format!(
                "SELECT g, quantile_cont({column}, 0.25) {finite}, quantile_cont({column}, 0.5) \
                 {finite}, quantile_cont({column}, 0.75) {finite} FROM main.t GROUP BY g"
            ),
        );
        let groups = body["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 4, "{column}: {body}");
        for row in expected {
            let group = groups
                .iter()
                .find(|group| group["label"] == row[0])
                .unwrap();
            assert_eq!(
                quartiles(group),
                row[1..],
                "{column} group {}: {body}",
                row[0]
            );
        }
    }
}

#[test]
fn stats_ask_for_one_quantile_list() {
    let engine = engine();
    profile(&engine, "t", "x");
    let queries = quantile_queries(&engine);
    assert!(!queries.is_empty(), "no quantile query was logged");
    for sql in &queries {
        assert!(asks_once_for_a_list(sql), "three quantile states: {sql}");
    }
}

#[test]
fn box_chart_asks_for_one_quantile_list() {
    let engine = engine();
    box_chart(&engine, "t", json!({"value": "x", "group": "g"}));
    let queries = quantile_queries(&engine);
    assert!(!queries.is_empty(), "no quantile query was logged");
    for sql in &queries {
        assert!(asks_once_for_a_list(sql), "three quantile states: {sql}");
    }
}
