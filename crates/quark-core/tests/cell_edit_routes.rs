//! An edited View takes the rowid route: a cell edit numbers its input by source position (SPL-22 T2).
// Option 1A: `row_number() OVER ()` over a row-wise, filter-free chain is the cache's `rowid + 1`.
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
/// The 1,234th source row, `id` 1233, raised far above every other price.
const EDITED_ROW: i64 = 1234;
const EDITED_PRICE: &str = "99999.5";

/// A cache-backed View `main.t` of 3,000 rows.
fn engine() -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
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
    "#,
    )
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "cell-edits".into(),
    };
    Engine::new(kind, conn).unwrap()
}

fn columns() -> Vec<String> {
    COLUMNS.map(str::to_owned).to_vec()
}

/// `buildCellEditSql` (frontend/src/lib/mutation-sql.ts), with `numbering` in place of
/// `row_number() OVER ()` so the guards can swap the window.
fn edit_with(
    numbering: &str,
    source: &str,
    columns: &[String],
    row: i64,
    target: &str,
    value: &str,
) -> String {
    let select: Vec<String> = columns
        .iter()
        .map(|column| {
            if column == target {
                format!(
                    "CASE WHEN \"__quark_row_number\" = {row} THEN cast_to_type('{value}', \"{column}\") ELSE \"{column}\" END AS \"{column}\""
                )
            } else {
                format!("\"{column}\"")
            }
        })
        .collect();
    format!(
        "SELECT {} FROM (\nSELECT *, {numbering} AS \"__quark_row_number\" FROM (\n{source}\n) AS cell_edit_source\n) AS cell_edit_numbered",
        select.join(", ")
    )
}

/// `buildCellEditSql`: `source` with one cell, found by its row number, set to `value`.
fn edit(source: &str, columns: &[String], row: i64, target: &str, value: &str) -> String {
    edit_with("row_number() OVER ()", source, columns, row, target, value)
}

/// `buildMutationSql`: `source` with `formula AS "m"` right of `price`; returns the new columns.
fn formula(source: &str, columns: &[String], formula: &str) -> (String, Vec<String>) {
    let mut select: Vec<String> = columns.iter().map(|c| format!("\"{c}\"")).collect();
    select.insert(3, format!("{formula} AS \"m\""));
    let mut columns = columns.to_vec();
    columns.insert(3, "m".to_owned());
    let sql = format!(
        "SELECT {} FROM (\n{source}\n) AS mutation_source",
        select.join(", ")
    );
    (sql, columns)
}

/// Each changed View the route tests cover, written by `change` over a source View.
type Change = fn(&str) -> String;

/// An edit of `price` on the edited row.
fn one_edit(view: &str) -> String {
    edit(view, &columns(), EDITED_ROW, "price", EDITED_PRICE)
}

/// Two stacked edits: the price above, then `sku` on another row.
fn two_edits(view: &str) -> String {
    edit(&one_edit(view), &columns(), 17, "sku", "SKU-EDITED")
}

/// The edit, then a formula over it.
fn edit_then_formula(view: &str) -> String {
    formula(&one_edit(view), &columns(), "\"price\" * 2").0
}

/// A formula, then the edit over it.
fn formula_then_edit(view: &str) -> String {
    let (sql, columns) = formula(view, &columns(), "\"qty\" + 1");
    edit(&sql, &columns, EDITED_ROW, "price", EDITED_PRICE)
}

const CHANGES: [(&str, Change); 4] = [
    ("an edit", one_edit),
    ("two stacked edits", two_edits),
    ("edit then formula", edit_then_formula),
    ("formula then edit", formula_then_edit),
];

/// The same View over a no-op LIMIT, which is no projection of the cached scan: rows numbered.
fn numbered_view() -> String {
    format!("SELECT * FROM ({VIEW}) LIMIT 9223372036854775807")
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
fn takes_rowid_route(engine: &Engine, sql: &str) -> bool {
    let target = Target::Sql(sql.to_owned());
    let request = deduped("grp", "price", "desc", 1);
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

#[test]
fn cell_edits_take_the_rowid_route() {
    let engine = engine();
    let generic: Vec<&str> = CHANGES
        .iter()
        .filter(|(_, change)| !takes_rowid_route(&engine, &change(VIEW)))
        .map(|(name, _)| *name)
        .collect();
    assert!(generic.is_empty(), "generic route: {generic:?}");
}

#[test]
fn edited_views_keep_the_numbered_rows_on_the_rowid_route() {
    let engine = engine();
    for (name, change) in CHANGES {
        let fast = change(VIEW);
        let slow = change(&numbered_view());
        assert!(takes_rowid_route(&engine, &fast), "{name}: rowid route");
        assert!(!takes_rowid_route(&engine, &slow), "{name}: numbered path");
        // Each qty ties about 300 rows, so the position decides nearly every kept row.
        for request in [
            deduped("grp", "price", "desc", 1),
            deduped("sku", "qty", "asc", 1),
            deduped("sku", "qty", "asc", 20),
            deduped("price", "id", "asc", 1),
        ] {
            let expected = page(&engine, &slow, &request);
            assert!(!expected.1.as_array().unwrap().is_empty(), "{name}");
            assert_eq!(page(&engine, &fast, &request), expected, "{name}");
        }
    }
}

#[test]
fn an_edited_row_that_wins_its_group_is_kept_on_the_rowid_route() {
    let engine = engine();
    let fast = one_edit(VIEW);
    assert!(takes_rowid_route(&engine, &fast));
    let request = deduped("grp", "price", "desc", 1);
    let (total, rows) = page(&engine, &fast, &request);
    assert_eq!(total, json!(50));
    // The edit numbers the source in file order, so row 1,234 is `id` 1233.
    let first = &rows.as_array().unwrap()[0];
    assert_eq!(first["id"], json!(EDITED_ROW - 1), "{first}");
    assert_eq!(first["price"], json!(99999.5), "{first}");
    assert_eq!(
        (total, rows),
        page(&engine, &one_edit(&numbered_view()), &request)
    );
}

#[test]
fn numbering_over_a_filter_sort_limit_group_or_distinct_stays_generic() {
    let engine = engine();
    let all = COLUMNS.map(|c| format!("\"{c}\"")).join(", ");
    for source in [
        format!("SELECT * FROM ({VIEW}) WHERE \"qty\" > 2"),
        format!("SELECT * FROM ({VIEW}) ORDER BY \"price\""),
        format!("SELECT * FROM ({VIEW}) LIMIT 100"),
        format!("SELECT {all} FROM ({VIEW}) GROUP BY {all}"),
        format!("SELECT DISTINCT * FROM ({VIEW})"),
    ] {
        let sql = edit(&source, &columns(), 5, "price", "1");
        assert!(!takes_rowid_route(&engine, &sql), "{source}");
    }
}

#[test]
fn other_windows_stay_generic() {
    let engine = engine();
    for numbering in [
        "row_number() OVER (ORDER BY \"price\")",
        "row_number() OVER (PARTITION BY \"grp\")",
        "rank() OVER ()",
        "count(*) OVER ()",
    ] {
        let sql = edit_with(numbering, VIEW, &columns(), 5, "price", "1");
        assert!(!takes_rowid_route(&engine, &sql), "{numbering}");
    }
}

#[test]
fn pattern_stars_stay_generic_but_select_list_stars_take_the_rowid_route() {
    let engine = engine();
    let all = COLUMNS.map(|c| format!("\"{c}\"")).join(", ");
    let plain =
        format!("SELECT {all} FROM (SELECT *, row_number() OVER () AS n FROM ({VIEW}) AS s) AS x");
    assert!(takes_rowid_route(&engine, &plain));
    for star in ["* LIKE '%'", "* ILIKE '%'", "* SIMILAR TO '.*'"] {
        let sql = format!(
            "SELECT {all} FROM (SELECT {star}, row_number() OVER () AS n FROM ({VIEW}) AS s) AS x"
        );
        assert!(!takes_rowid_route(&engine, &sql), "{star}");
    }
}

/// Reverse BIGINT keys expose a carried column mistaken for the cache position.
fn assert_star_stays_generic_and_matches_numbering(star: &str, select: &str) {
    let engine = engine();
    engine
        .read(None, |conn| {
            conn.execute_batch(
                r#"ATTACH ':memory:' AS "cache_fedcba9876543210";
                CREATE TABLE "cache_fedcba9876543210".main.data AS
                    SELECT 2999 - id AS k, grp, id AS price FROM main.t;
                CREATE VIEW main.d AS SELECT * FROM "cache_fedcba9876543210".main.data;
                COMMENT ON VIEW main.d IS 'quark:columnar:"cache_fedcba9876543210".main.data';"#,
            )
            .unwrap();
        })
        .unwrap();
    let query = |source: &str| {
        format!(
            "SELECT {select}, n FROM (SELECT {star}, row_number() OVER () AS n FROM ({source}) AS s) AS x"
        )
    };
    let plain = "SELECT grp, price, n FROM
        (SELECT *, row_number() OVER () AS n FROM (SELECT * FROM main.d) AS s) AS x";
    assert!(takes_rowid_route(&engine, plain), "plain-star control");
    let sql = query("SELECT * FROM main.d");
    let numbered = query("SELECT * FROM main.d LIMIT 9223372036854775807");
    assert!(!takes_rowid_route(&engine, &numbered), "{star}: numbering");
    let requests = [
        json!({"dedupe_columns": ["grp"]}),
        json!({}),
        json!({"sorts": [{"column": "grp", "direction": "asc"}]}),
    ];
    for controls in requests {
        let mut request: QueryRequest = serde_json::from_value(controls).unwrap();
        request.page = 1;
        request.page_size = 100;
        let expected = page(&engine, &numbered, &request);
        assert!(!expected.1.as_array().unwrap().is_empty(), "{star}");
        assert_eq!(page(&engine, &sql, &request), expected, "{star}");
    }
    assert!(!takes_rowid_route(&engine, &sql), "{star}: generic route");
}

#[test]
fn aliased_star_as_rowid_stays_generic_and_matches_numbering() {
    assert_star_stays_generic_and_matches_numbering(
        "* AS rowid",
        "rowid_1 AS grp, rowid_2 AS price",
    );
}

#[test]
fn aliased_star_without_as_stays_generic_and_matches_numbering() {
    assert_star_stays_generic_and_matches_numbering("*rowid", "rowid_1 AS grp, rowid_2 AS price");
}

#[test]
fn aliased_star_quoted_rowid_stays_generic_and_matches_numbering() {
    assert_star_stays_generic_and_matches_numbering(
        "* AS \"RowID\"",
        "rowid_1 AS grp, rowid_2 AS price",
    );
}

#[test]
fn modified_stars_stay_generic_and_match_numbering() {
    for (star, select) in [
        ("* EXCLUDE (k)", "grp, price"),
        ("* REPLACE (price + 1 AS price)", "grp, price"),
        ("* RENAME (k AS key)", "grp, price"),
        ("COLUMNS('grp|price')", "grp, price"),
        ("s.*", "grp, price"),
    ] {
        assert_star_stays_generic_and_matches_numbering(star, select);
    }
}
