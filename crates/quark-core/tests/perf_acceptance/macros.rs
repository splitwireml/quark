//! Formula Views over the six row-wise built-in macros dedupe at the rowid route's cost (SPL-22 T1).
// The width case runs on every `cargo test` once `QUARK_PERF_WIDTH` is set (see `widths`); the 2M
// parity case is ignored like SPL-13's, as it needs the 2M-row sources and no timing.
// clippy.toml allows unwrap only inside `#[test]` fns; the helpers below are test code too.

use super::dedupe::{GROUPS, Source, above, add_width_case, deduped, mutation_sql, sources};
use super::dedupe_parity::{assert_same_pages, fast_and_numbered};
use super::*;
use quark_core::relation::filtered::filtered;

/// The six macros as formulas. `list_append` appends to a split; `macro_routes.rs` also covers
/// the bracket literal's `main.list_value` constructor.
const MACROS: [(&str, &str); 6] = [
    ("nullif", "nullif(\"qty\", 0)"),
    ("date_add", "date_add(\"ordered\", INTERVAL 1 DAY)"),
    ("split_part", "split_part(\"sku\", '-', 2)"),
    ("fdiv", "fdiv(\"price\", 2)"),
    ("fmod", "fmod(\"price\", 7)"),
    (
        "list_append",
        "list_append(string_split(\"sku\", '-'), \"region\")",
    ),
];

/// `buildMutationSql`: the View with `expression AS "m"` right of `price`.
fn with_macro(source: &Source, expression: &str) -> String {
    mutation_sql(&source.view_sql, &source.columns, 3, expression, "m")
}

/// Whether the deduped relation over `target` reads the cache by rowid.
fn takes_rowid_route(source: &Source, target: &Target) -> bool {
    let engine = sources().state.engine_for_node(&source.view_node).unwrap();
    let request: QueryRequest = serde_json::from_value(deduped("grp", "price", above(0))).unwrap();
    engine
        .read(None, |conn| filtered(conn, target, &request).unwrap().sql)
        .unwrap()
        .contains("WHERE rowid IN (")
}

#[test]
fn macro_formula_views_cost_the_same_at_8_and_52_columns() {
    let widths = widths();
    if widths == Widths::Skip {
        println!("skipped: set QUARK_PERF_WIDTH=ratio (or =all) to run the width case");
        return;
    }
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut table = Table::default();
    for (name, expression) in MACROS {
        let view = |source: &Source| with_macro(source, expression);
        let body = || deduped("grp", "price", above(0));
        let case = format!("/sql, {name} formula, dedupe on grp");
        add_width_case(&mut table, &runtime, &case, view, body, GROUPS);
    }
    if widths == Widths::RatioOnly {
        for (step, _, cap) in &mut table.0 {
            if !step.ends_with("within 1.5x") {
                *cap = None;
            }
        }
    }
    table.finish();
}

#[test]
#[ignore = "needs the 2M-row sources; run with --ignored in a release build"]
fn macro_formula_views_keep_the_same_rows_on_the_fast_and_the_numbering_path() {
    let _serial = SERIAL.blocking_lock();
    let source = &sources().narrow;
    let price = json!([{"column": "price", "direction": "desc"}]);
    let qty = json!([{"column": "qty", "direction": "asc"}]);
    for (name, expression) in MACROS {
        let (fast, numbered) = fast_and_numbered(source, |source| with_macro(source, expression));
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
