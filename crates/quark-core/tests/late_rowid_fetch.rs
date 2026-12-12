//! Filtered, unsorted, undeduped pages over a cached target fetch rows late (SPL-24 T2, R2).
// Today such a page runs `… WHERE <filters> LIMIT ? OFFSET ?`, which reads every column of every
// matching row up to the offset. The late fetch picks the page's rowids first and reads the full
// rows of those 100 only: `WHERE rowid IN (SELECT rowid … LIMIT ? OFFSET ?) ORDER BY rowid`.
// DuckDB's QueryLog captures the SQL the engine sends; the page query is the one with
// `LIMIT ? OFFSET ?`, and it takes the late route when it selects by `rowid IN (`.
#![allow(clippy::unwrap_used)]

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;
use serde_json::{Value, json};

const CACHE: &str = "\"cache_0123456789abcdef\".main.data";

/// A cache-backed View `main.t` of `rows` rows (`id`, `grp`, `price`, `qty`, `sku`) that the
/// QueryLog records from the start. `extra` runs after it, before the engine locks.
fn engine(rows: u64, extra: &str) -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
        r#"
        ATTACH ':memory:' AS "cache_0123456789abcdef";
        CREATE TABLE {CACHE} AS SELECT
            i AS id, (hash(i) % 50)::INTEGER AS grp,
            round((hash(i + 1) % 1000000) / 100.0, 2) AS price,
            (hash(i + 2) % 100)::INTEGER AS qty,
            'SKU-' || lpad(i::VARCHAR, 9, '0') AS sku
            FROM range({rows}) r(i);
        CREATE VIEW main.t AS SELECT * FROM {CACHE};
        COMMENT ON VIEW main.t IS 'quark:columnar:{CACHE}';
        {extra}
        CALL enable_logging('QueryLog');
        "#,
    ))
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "late-fetch".into(),
    };
    Engine::new(kind, conn).unwrap()
}

/// The UI's View over the cached source, and the same View with a formula column (row-wise).
const VIEW: &str = "SELECT * FROM main.t";
const FORMULA: &str = "SELECT \"id\", \"grp\", \"price\", \"price\" * 2 AS \"p2\", \"qty\", \"sku\" \
                       FROM (\nSELECT * FROM main.t\n) AS mutation_source";

fn targets() -> [Target; 3] {
    [
        Target::Dataset(dataset_id("main", "t")),
        Target::Sql(VIEW.into()),
        Target::Sql(FORMULA.into()),
    ]
}

/// Page `page` of `qty > 10`, unsorted and not deduped. `floor` adds an `id > floor` filter that
/// keeps every row, so each page has its own result key and is never served from a result table.
fn qty_above_10(page: i64, floor: i64) -> QueryRequest {
    serde_json::from_value(json!({
        "page": page, "page_size": 100,
        "filters": [
            {"column": "qty", "operator": ">", "value": 10},
            {"column": "id", "operator": ">", "value": floor},
        ],
    }))
    .unwrap()
}

fn page(engine: &Engine, target: &Target, request: &QueryRequest) -> Value {
    let body = engine
        .read(None, |conn| {
            run_page(engine, conn, target, request, Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected JSON")
    };
    body
}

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

/// Runs one page on a fresh log and returns the page query the engine sent.
fn page_query(engine: &Engine, target: &Target, request: &QueryRequest) -> String {
    engine
        .read(None, |conn| {
            conn.execute_batch("CALL truncate_duckdb_logs()")
        })
        .unwrap()
        .unwrap();
    page(engine, target, request);
    let pages: Vec<String> = logged_queries(engine)
        .into_iter()
        .filter(|sql| sql.contains("LIMIT ? OFFSET ?"))
        .collect();
    assert_eq!(pages.len(), 1, "{target:?}: {pages:?}");
    pages.into_iter().next().unwrap()
}

fn takes_late_fetch(engine: &Engine, target: &Target) -> bool {
    page_query(engine, target, &qty_above_10(3, -1)).contains("rowid IN (")
}

/// Today's plain path, run directly: the View's rows, filtered, in scan order, by LIMIT/OFFSET.
fn expected_rows(engine: &Engine, target: &Target, offset: i64) -> Vec<Value> {
    let view = match target {
        Target::Dataset(_) => VIEW,
        Target::Sql(sql) => sql,
    };
    engine
        .read(None, |conn| {
            let sql = format!(
                "SELECT to_json(r)::VARCHAR FROM (SELECT * FROM ({view}) AS v \
                 WHERE \"qty\" > 10 LIMIT 100 OFFSET {offset}) AS r"
            );
            let mut statement = conn.prepare(&sql).unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .map(|json| serde_json::from_str(&json.unwrap()).unwrap())
                .collect::<Vec<Value>>()
        })
        .unwrap()
}

#[test]
fn late_fetched_pages_return_the_plain_paths_rows_in_its_order() {
    let engine = engine(2_000_000, "");
    let matching: i64 = engine
        .read(None, |conn| {
            conn.query_row("SELECT count(*) FROM main.t WHERE qty > 10", [], |row| {
                row.get(0)
            })
        })
        .unwrap()
        .unwrap();
    let last = (matching + 99) / 100;
    let mut floor = -1;
    for target in targets() {
        for page_number in [1, 5_001, last] {
            floor -= 1;
            let body = page(&engine, &target, &qty_above_10(page_number, floor));
            assert_eq!(body["total_rows"], matching, "{target:?}");
            let expected = expected_rows(&engine, &target, (page_number - 1) * 100);
            assert!(!expected.is_empty(), "{target:?} page {page_number}");
            assert_eq!(
                body["rows"].as_array().unwrap(),
                &expected,
                "{target:?} page {page_number}"
            );
        }
    }
}

#[test]
fn filtered_unsorted_pages_return_plain_display_sql() {
    let engine = engine(3_000, "");
    for target in targets() {
        let source = match &target {
            Target::Dataset(_) => "\"main\".\"t\"".to_owned(),
            Target::Sql(sql) => format!("({sql})"),
        };
        for page_number in [1, 3] {
            let body = page(&engine, &target, &qty_above_10(page_number, -1));
            let sql = body["sql"].as_str().unwrap();
            assert_eq!(
                sql,
                format!(
                    "SELECT * FROM (SELECT * FROM {source} WHERE (\"qty\" > 10 AND \"id\" > -1))"
                ),
                "{target:?}"
            );
            assert!(!sql.contains("row_number"), "{sql}");
            assert!(!sql.contains("__quark_position"), "{sql}");
            let rows = engine
                .read(None, |conn| {
                    let mut statement = conn
                        .prepare(&format!(
                            "SELECT to_json(r)::VARCHAR FROM ({sql} LIMIT 100 OFFSET {}) AS r",
                            (page_number - 1) * 100
                        ))
                        .unwrap();
                    statement
                        .query_map([], |row| row.get::<_, String>(0))
                        .unwrap()
                        .map(|json| serde_json::from_str::<Value>(&json.unwrap()).unwrap())
                        .collect::<Vec<_>>()
                })
                .unwrap();
            assert_eq!(rows.len(), 100);
            assert_eq!(body["rows"].as_array().unwrap(), &rows, "{target:?}");
        }
        for controls in [
            json!({"sorts": [{"column": "qty", "direction": "asc"}]}),
            json!({"dedupe_columns": ["grp"]}),
        ] {
            let mut request = qty_above_10(1, -1);
            let controls: QueryRequest = serde_json::from_value(controls).unwrap();
            request.sorts = controls.sorts;
            request.dedupe_columns = controls.dedupe_columns;
            let body = page(&engine, &target, &request);
            let sql = body["sql"].as_str().unwrap();
            assert!(sql.contains("row_number"), "{target:?}: {sql}");
            assert!(sql.contains("__quark_position"), "{target:?}: {sql}");
        }
    }
}

#[test]
fn filtered_unsorted_pages_on_cached_and_row_wise_targets_fetch_late() {
    let engine = engine(3_000, "");
    let plain: Vec<String> = targets()
        .iter()
        .filter(|target| !takes_late_fetch(&engine, target))
        .map(|target| {
            let sql = page_query(&engine, target, &qty_above_10(3, -2));
            format!("{target:?}: {sql}")
        })
        .collect();
    assert!(plain.is_empty(), "plain path: {plain:#?}");
}

#[test]
fn live_files_rowid_columns_and_non_row_wise_views_keep_the_plain_path() {
    // A live CSV: a dataset View over the file, with no columnar cache behind it.
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("live.csv");
    let csv = csv.to_string_lossy().replace('\'', "''");
    let engine = engine(
        3_000,
        &format!(
            "COPY main.t TO '{csv}' (HEADER); \
             CREATE VIEW main.live AS SELECT * FROM read_csv('{csv}');"
        ),
    );
    let live = Target::Dataset(dataset_id("main", "live"));
    assert!(!takes_late_fetch(&engine, &live), "live CSV");

    // Views that are not row-wise: numbered by a no-op LIMIT, and grouped.
    for sql in [
        "SELECT * FROM (SELECT * FROM main.t) LIMIT 9223372036854775807",
        "SELECT grp AS id, max(qty) AS qty, count(*) AS n FROM main.t GROUP BY grp",
    ] {
        assert!(
            !takes_late_fetch(&engine, &Target::Sql(sql.into())),
            "{sql}"
        );
    }

    // A source with a real column named rowid, which shadows DuckDB's physical row id.
    let engine = engine_with_rowid_column();
    for target in [
        Target::Dataset(dataset_id("main", "r")),
        Target::Sql("SELECT * FROM main.r".into()),
    ] {
        assert!(!takes_late_fetch(&engine, &target), "{target:?}");
    }
}

/// A cache-backed View `main.r` whose cache has a column named `rowid`.
fn engine_with_rowid_column() -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        r#"
        ATTACH ':memory:' AS "cache_fedcba9876543210";
        CREATE TABLE "cache_fedcba9876543210".main.data AS
            SELECT 2999 - i AS rowid, i AS id, (hash(i + 2) % 100)::INTEGER AS qty
            FROM range(3000) r(i);
        CREATE VIEW main.r AS SELECT * FROM "cache_fedcba9876543210".main.data;
        COMMENT ON VIEW main.r IS 'quark:columnar:"cache_fedcba9876543210".main.data';
        CALL enable_logging('QueryLog');
        "#,
    )
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "late-fetch-rowid".into(),
    };
    Engine::new(kind, conn).unwrap()
}
