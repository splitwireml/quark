//! Cell-edited Views dedupe at the rowid route's cost, as edits number rows by source position (SPL-22 T2).
// The width case runs once `QUARK_PERF_WIDTH` is set (see `widths`); the 2M parity case is ignored
// like SPL-13's, as it needs the 2M-row sources and no timing.
// clippy.toml allows unwrap only inside `#[test]` fns; the helpers below are test code too.

use super::dedupe::{ALL, GROUPS, Source, above, add_width_case, deduped, mutation_sql, sources};
use super::dedupe_parity::{assert_same_pages, fast_and_numbered};
use super::macros::takes_rowid_route;
use super::*;
use quark_core::shared::sql::quote_ident;

/// The 1,234th source row, `id` 1233, raised far above every other price.
const EDITED_ROW: i64 = 1234;
const EDITED_PRICE: &str = "99999999.5";

/// `buildCellEditSql` (frontend/src/lib/mutation-sql.ts): `source` with one cell, found by its row
/// number, set to `value`.
fn cell_edit_sql(source: &str, columns: &[String], row: i64, target: &str, value: &str) -> String {
    let select: Vec<String> = columns
        .iter()
        .map(|column| {
            let quoted = quote_ident(column);
            if column == target {
                format!(
                    "CASE WHEN \"__quark_row_number\" = {row} THEN cast_to_type('{value}', {quoted}) ELSE {quoted} END AS {quoted}"
                )
            } else {
                quoted
            }
        })
        .collect();
    format!(
        "SELECT {} FROM (\nSELECT *, row_number() OVER () AS \"__quark_row_number\" FROM (\n{source}\n) AS cell_edit_source\n) AS cell_edit_numbered",
        select.join(", ")
    )
}

/// The View with `price` edited on the edited row.
fn one_edit(source: &Source) -> String {
    cell_edit_sql(
        &source.view_sql,
        &source.columns,
        EDITED_ROW,
        "price",
        EDITED_PRICE,
    )
}

/// Two stacked edits: the price, then `region` on another row.
fn two_edits(source: &Source) -> String {
    cell_edit_sql(&one_edit(source), &source.columns, 17, "region", "edited")
}

/// The edit, then a formula `p2` right of `price`.
fn edit_then_formula(source: &Source) -> String {
    mutation_sql(&one_edit(source), &source.columns, 3, "\"price\" * 2", "p2")
}

/// The formula, then the edit.
fn formula_then_edit(source: &Source) -> String {
    let mut columns = source.columns.clone();
    columns.insert(3, "p2".to_owned());
    cell_edit_sql(
        &source.with_formula(),
        &columns,
        EDITED_ROW,
        "price",
        EDITED_PRICE,
    )
}

/// A change the user made, written over a source's View.
type Change = fn(&Source) -> String;

const CHANGES: [(&str, Change); 4] = [
    ("an edit", one_edit),
    ("two stacked edits", two_edits),
    ("edit then formula", edit_then_formula),
    ("formula then edit", formula_then_edit),
];

#[test]
fn cell_edited_views_cost_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut table = Table::default();
    let cases = [
        ("an edit, dedupe on grp", "grp", one_edit as Change, GROUPS),
        ("an edit, dedupe on sku", "sku", one_edit, ALL),
        ("two stacked edits, dedupe on grp", "grp", two_edits, GROUPS),
        (
            "formula then edit, dedupe on grp",
            "grp",
            formula_then_edit,
            GROUPS,
        ),
    ];
    for (case, key, view, kept) in cases {
        let body = || deduped(key, "price", above(0));
        let case = format!("/sql, {case}");
        add_width_case(&mut table, &runtime, &case, view, body, kept);
    }
    table.finish_widths(&widths);
}

#[test]
#[ignore = "needs the 2M-row sources; run with --ignored in a release build"]
fn cell_edited_views_keep_the_same_rows_on_the_fast_and_the_numbering_path() {
    let _serial = SERIAL.blocking_lock();
    let source = &sources().narrow;
    let price = json!([{"column": "price", "direction": "desc"}]);
    let qty = json!([{"column": "qty", "direction": "asc"}]);
    for (name, change) in CHANGES {
        let (fast, numbered) = fast_and_numbered(source, change);
        assert!(takes_rowid_route(source, &fast), "{name}");
        let cases = [
            (
                name,
                json!({"sorts": price, "dedupe_columns": ["grp"]}),
                vec![1],
            ),
            // Each qty ties about 20,000 rows, so position orders nearly every row.
            (
                name,
                json!({"sorts": qty, "dedupe_columns": ["sku"]}),
                vec![1, 20_000],
            ),
        ];
        assert_same_pages(&source.view_node, &fast, &numbered, &cases);
    }
}

#[test]
#[ignore = "needs the 2M-row sources; run with --ignored in a release build"]
fn an_edited_row_that_wins_its_group_is_kept_at_2m_rows() {
    let _serial = SERIAL.blocking_lock();
    let source = &sources().narrow;
    let (fast, _) = fast_and_numbered(source, one_edit);
    assert!(takes_rowid_route(source, &fast));
    let engine = sources().state.engine_for_node(&source.view_node).unwrap();
    let request: QueryRequest = serde_json::from_value(json!({
        "page": 1, "page_size": 100,
        "sorts": [{"column": "price", "direction": "desc"}],
        "dedupe_columns": ["grp"],
    }))
    .unwrap();
    let page = engine
        .read(None, |conn| {
            run_page(&engine, conn, &fast, &request, Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(page) = page else {
        panic!("expected a JSON page");
    };
    // The edit numbers the source in file order, so row 1,234 is `id` 1233.
    let first = &page["rows"][0];
    assert_eq!(first["id"], json!(EDITED_ROW - 1), "{first}");
    assert_eq!(first["price"], json!(99_999_999.5), "{first}");
}

#[test]
#[ignore = "needs the 2M-row sources; run with --ignored"]
fn a_late_edited_row_wins_its_group_and_matches_numbering_at_2m_rows() {
    let _serial = SERIAL.blocking_lock();
    let source = &sources().narrow;
    // Past the first row group (122,880 rows), near the end of the imported cache.
    let edited_row = 1_999_000;
    let (fast, numbered) = fast_and_numbered(source, |source| {
        cell_edit_sql(
            &source.view_sql,
            &source.columns,
            edited_row,
            "price",
            EDITED_PRICE,
        )
    });
    assert!(takes_rowid_route(source, &fast));
    assert!(!takes_rowid_route(source, &numbered));
    let controls = json!({
        "sorts": [{"column": "price", "direction": "desc"}],
        "dedupe_columns": ["grp"],
    });
    assert_same_pages(
        &source.view_node,
        &fast,
        &numbered,
        &[("late winning edit", controls.clone(), vec![1])],
    );
    let engine = sources().state.engine_for_node(&source.view_node).unwrap();
    let mut request: QueryRequest = serde_json::from_value(controls).unwrap();
    request.page = 1;
    request.page_size = 100;
    let page = engine
        .read(None, |conn| {
            run_page(&engine, conn, &fast, &request, Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(page) = page else {
        panic!("expected a JSON page");
    };
    let first = &page["rows"][0];
    assert_eq!(page["total_rows"], json!(50));
    assert_eq!(first["id"], json!(edited_row - 1), "{first}");
    assert_eq!(first["price"], json!(99_999_999.5), "{first}");
}
