//! Formula Views over DuckDB's six row-wise built-in macros take the rowid route (SPL-22 T1).
#![allow(clippy::unwrap_used)]

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::filtered::filtered;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use serde_json::{Value, json};

/// The View the UI opens over the cached source.
const VIEW: &str = "SELECT * FROM main.t";
const COLUMNS: [&str; 6] = ["id", "grp", "price", "qty", "ordered", "sku"];

/// A cache-backed View `main.t` of 3,000 rows. `extra` runs after it, before the engine locks.
fn engine(extra: &str) -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
        r#"
        ATTACH ':memory:' AS "cache_0123456789abcdef";
        CREATE TABLE "cache_0123456789abcdef".main.data AS SELECT
            i AS id, (hash(i) % 50)::INTEGER AS grp,
            round((hash(i + 1) % 100000) / 100.0, 2) AS price,
            (hash(i + 2) % 10)::INTEGER AS qty,
            DATE '2020-01-01' + (hash(i + 3) % 1500)::INTEGER AS ordered,
            'SKU-' || lpad(i::VARCHAR, 9, '0') AS sku
            FROM range(3000) r(i);
        CREATE VIEW main.t AS SELECT * FROM "cache_0123456789abcdef".main.data;
        COMMENT ON VIEW main.t IS 'quark:columnar:"cache_0123456789abcdef".main.data';
        {extra}
    "#
    ))
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "macros".into(),
    };
    Engine::new(kind, conn).unwrap()
}

/// `buildMutationSql`: `source` with `formula AS "m"` right of `price`.
fn formula(source: &str, formula: &str) -> String {
    let mut select: Vec<String> = COLUMNS.iter().map(|c| format!("\"{c}\"")).collect();
    select.insert(3, format!("{formula} AS \"m\""));
    format!(
        "SELECT {} FROM (\n{source}\n) AS mutation_source",
        select.join(", ")
    )
}

/// The same View over a no-op LIMIT, which is no projection of the cached scan: rows numbered.
fn numbered(expression: &str) -> String {
    formula(
        &format!("SELECT * FROM ({VIEW}) LIMIT 9223372036854775807"),
        expression,
    )
}

fn deduped(key: &str, sort: &str, direction: &str, page: i64) -> QueryRequest {
    serde_json::from_value(json!({
        "page": page, "page_size": 100,
        "sorts": [{"column": sort, "direction": direction}],
        "dedupe_columns": [key],
    }))
    .unwrap()
}

/// Whether the deduped relation reads the cache by rowid, as `filtered` builds it for stats.
fn takes_rowid_route(engine: &Engine, sql: &str, key: &str) -> bool {
    let target = Target::Sql(sql.to_owned());
    let request = deduped(key, "price", "desc", 1);
    engine
        .read(None, |conn| filtered(conn, &target, &request).unwrap().sql)
        .unwrap()
        .contains("WHERE rowid IN (")
}

fn page(engine: &Engine, sql: &str, request: &QueryRequest) -> (Value, Value) {
    let target = Target::Sql(sql.to_owned());
    let body = engine
        .read(None, |conn| {
            run_page(engine, conn, &target, request, Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected JSON")
    };
    (body["total_rows"].clone(), body["rows"].clone())
}

/// The six macros, each as a formula over the fixture's columns.
const MACROS: [(&str, &str); 6] = [
    ("nullif", "nullif(\"qty\", 0)"),
    ("date_add", "date_add(\"ordered\", INTERVAL 1 DAY)"),
    ("split_part", "split_part(\"sku\", '-', 2)"),
    ("fdiv", "fdiv(\"price\", 2)"),
    ("fmod", "fmod(\"price\", 7)"),
    // Keep this case alongside the bracket-literal coverage below.
    (
        "list_append",
        "list_append(string_split(\"sku\", '-'), \"sku\")",
    ),
];

#[test]
fn list_literal_macro_formula_takes_the_rowid_route_and_keeps_the_numbered_rows() {
    let engine = engine("");
    let expression = "list_append([\"qty\"], \"grp\")";
    let fast = formula(VIEW, expression);
    let slow = numbered(expression);
    assert!(takes_rowid_route(&engine, &fast, "grp"));
    assert!(!takes_rowid_route(&engine, &slow, "grp"));
    for request in [
        deduped("grp", "price", "desc", 1),
        deduped("m", "qty", "asc", 1),
    ] {
        assert_eq!(
            page(&engine, &fast, &request),
            page(&engine, &slow, &request)
        );
    }
}

#[test]
fn six_macro_formulas_take_the_rowid_route_and_keep_the_numbered_rows() {
    let engine = engine("");
    let mut generic = Vec::new();
    for (name, expression) in MACROS {
        let fast = formula(VIEW, expression);
        let slow = numbered(expression);
        assert!(
            !takes_rowid_route(&engine, &slow, "grp"),
            "{name}: numbered path"
        );
        if !takes_rowid_route(&engine, &fast, "grp") {
            generic.push(name);
        }
        // Each qty ties about 300 rows, so the position decides nearly every kept row.
        for request in [
            deduped("grp", "price", "desc", 1),
            deduped("sku", "qty", "asc", 1),
            deduped("sku", "qty", "asc", 20),
            deduped("m", "id", "asc", 1),
        ] {
            let expected = page(&engine, &slow, &request);
            assert!(!expected.1.as_array().unwrap().is_empty(), "{name}");
            assert_eq!(page(&engine, &fast, &request), expected, "{name}");
        }
    }
    assert!(generic.is_empty(), "generic route: {generic:?}");
}

#[test]
fn expanded_macro_bodies_already_take_the_rowid_route() {
    // The bodies the six macros expand to (default_functions.cpp): only the macro check differs.
    let engine = engine("");
    for expression in [
        "CASE WHEN \"qty\" = 0 THEN NULL ELSE \"qty\" END",
        "\"ordered\" + INTERVAL 1 DAY",
        "floor(\"price\" / 2)",
        "\"price\" - 7 * floor(\"price\" / 7)",
        "list_concat(string_split(\"sku\", '-'), list_value(\"sku\"))",
    ] {
        let sql = formula(VIEW, expression);
        assert!(takes_rowid_route(&engine, &sql, "grp"), "{expression}");
    }
}

#[test]
fn aggregate_unnesting_and_volatile_macros_stay_generic() {
    let engine = engine("");
    let aggregates = ["geomean(\"price\")", "weighted_avg(\"price\", \"qty\")"];
    for expression in aggregates {
        // An aggregate binds only without the other columns.
        let sql = format!("SELECT {expression} AS \"m\" FROM (\n{VIEW}\n) AS mutation_source");
        assert!(!takes_rowid_route(&engine, &sql, "m"), "{expression}");
    }
    for expression in [
        "generate_subscripts(string_split(\"sku\", '-'), 1)",
        "ago(INTERVAL 1 DAY)",
    ] {
        let sql = formula(VIEW, expression);
        assert!(!takes_rowid_route(&engine, &sql, "grp"), "{expression}");
    }
}

#[test]
fn a_same_named_macro_in_an_attached_catalog_keeps_the_view_generic() {
    let engine = engine(
        "ATTACH ':memory:' AS other; \
         CREATE MACRO other.main.fdiv(a, b) AS a + b; \
         CREATE MACRO other.main.nullif(a, b) AS a;",
    );
    for expression in ["fdiv(\"price\", 2)", "nullif(\"qty\", 0)"] {
        let sql = formula(VIEW, expression);
        assert!(!takes_rowid_route(&engine, &sql, "grp"), "{expression}");
    }
    // Macros the attached catalog doesn't shadow still take the rowid route.
    let sql = formula(VIEW, "fmod(\"price\", 7)");
    assert!(takes_rowid_route(&engine, &sql, "grp"));
}

#[test]
fn matching_user_macro_bodies_and_shadowed_list_constructors_stay_generic() {
    let engine = engine(
        "ATTACH ':memory:' AS other; \
         CREATE MACRO other.main.fdiv(x, y) AS floor(x / y); \
         CREATE MACRO other.main.list_value(e) AS [e];",
    );
    for expression in ["fdiv(\"price\", 2)", "list_append([\"qty\"], \"grp\")"] {
        let sql = formula(VIEW, expression);
        assert!(!takes_rowid_route(&engine, &sql, "grp"), "{expression}");
    }
}

#[test]
fn other_qualified_functions_stay_generic() {
    let engine = engine("");
    for expression in ["main.abs(\"qty\")", "main.fdiv(\"price\", 2)"] {
        let sql = formula(VIEW, expression);
        assert!(!takes_rowid_route(&engine, &sql, "grp"), "{expression}");
    }
}
