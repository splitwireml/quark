//! Filtered, unsorted, undeduped pages defer their null fractions (SPL-24 T9, plan R1, Q5).
// On the 2M-row NULL fixture every column but `id` and `sku` has NULLs, so without deferral the
// page would measure nearly every column inline and grow with width. Past L83's bounds (over
// 100,000 rows, over 100 matches) the page sends `null` for the nullable columns and 0.0 for the
// NULL-free ones, and `run_null_fractions` fills them exactly. The width case runs once
// `QUARK_PERF_WIDTH` is set (see `widths`); the 30 ms cap is `#[ignore]`.

use super::dedupe::{Source, sources, timed_sql_page};
use super::nulls::interleaved_nulls;
use super::sorted::timed_dataset_page;
use super::spl22_baseline::null_sources;
use super::*;
use quark_core::features::pages::service::run_null_fractions;
use quark_core::runtime::engine::Engine;
use quark_core::shared::sql::quote_ident;
use std::sync::Arc;

const PAGE_CAP_MS: f64 = 30.0;
const PAGE_RATIO: f64 = 2.0;
/// The fixture's NULL-free columns; every other column has NULLs.
const NULL_FREE: [&str; 2] = ["id", "sku"];

/// The first page of 100 rows, unsorted and undeduped, behind a filter no earlier request used
/// that keeps all 2M rows.
fn first_page() -> Value {
    let fresh = FRESH.fetch_add(1, Ordering::Relaxed);
    json!({
        "page": 1,
        "page_size": 100,
        "filters": [{"column": "id", "operator": ">", "value": -1 - fresh}],
    })
}

/// The source's dataset target and its `/sql` target, each with the engine that serves it.
fn routes(source: &Source) -> [(Arc<Engine>, Target, String); 2] {
    let state = &sources().state;
    [
        (
            state.engine_for_node(source.node).unwrap(),
            Target::Dataset(source.dataset.clone()),
            source.table.clone(),
        ),
        (
            state.engine_for_node(&source.view_node).unwrap(),
            Target::Sql(source.view_sql.clone()),
            format!("({})", source.view_sql),
        ),
    ]
}

/// Each column's `null_fraction`, by name.
fn fractions(body: &Value) -> Vec<(String, Value)> {
    body["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| {
            let name = column["name"].as_str().unwrap().to_owned();
            (name, column["null_fraction"].clone())
        })
        .collect()
}

fn json_page(engine: &Engine, target: &Target, body: &Value) -> Value {
    let request: QueryRequest = serde_json::from_value(body.clone()).unwrap();
    let page = engine
        .read(None, |conn| {
            run_page(engine, conn, target, &request, Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(page) = page else {
        panic!("expected JSON")
    };
    page
}

/// Asserts the page is pending: `null` for every nullable column, 0.0 for the NULL-free ones.
fn assert_pending(page: &Value, case: &str) {
    for (name, fraction) in fractions(page) {
        if NULL_FREE.contains(&name.as_str()) {
            assert_eq!(fraction, json!(0.0), "{case}: {name}");
        } else {
            assert_eq!(fraction, Value::Null, "{case}: {name} was measured inline");
        }
    }
}

#[test]
#[ignore = "needs the 2M-row sources; run with --ignored"]
fn filtered_null_fixture_page_defers_then_follow_up_matches_inline() {
    let _serial = SERIAL.blocking_lock();
    let body = json!({
        "page": 1,
        "page_size": 100,
        "filters": [{"column": "id", "operator": ">=", "value": 500_000}],
    });
    let request: QueryRequest = serde_json::from_value(body.clone()).unwrap();
    for source in null_sources() {
        for (engine, target, from) in routes(source) {
            let case = format!("{} {target:?}", source.node);
            let page = json_page(&engine, &target, &body);
            assert_eq!(page["total_rows"], 1_500_000, "{case}");
            assert_eq!(page["rows"].as_array().unwrap().len(), 100, "{case}");
            assert_pending(&page, &case);

            let exact = engine
                .read(None, |conn| {
                    run_null_fractions(&engine, conn, &target, &request)
                })
                .unwrap()
                .unwrap();
            let exact = serde_json::to_value(exact).unwrap();
            assert_eq!(exact["total_rows"], 1_500_000, "{case}");
            let names: Vec<_> = fractions(&page).into_iter().map(|(name, _)| name).collect();
            let measured = names
                .iter()
                .map(|name| {
                    format!(
                        "avg(CASE WHEN {} IS NULL THEN 1.0 ELSE 0.0 END)",
                        quote_ident(name)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let inline: Vec<f64> = engine
                .read(None, |conn| {
                    conn.query_row(
                        &format!("SELECT {measured} FROM {from} AS t WHERE id >= 500000"),
                        [],
                        |row| {
                            (0..names.len())
                                .map(|k| row.get::<_, f64>(k))
                                .collect::<Result<Vec<_>, _>>()
                        },
                    )
                    .unwrap()
                })
                .unwrap();
            let followed: Vec<(String, Value)> = fractions(&exact);
            assert_eq!(
                followed.iter().map(|(name, _)| name).collect::<Vec<_>>(),
                names.iter().collect::<Vec<_>>(),
                "{case}"
            );
            for ((name, fraction), expected) in followed.iter().zip(&inline) {
                assert_eq!(fraction.as_f64(), Some(*expected), "{case}: {name}");
                if !NULL_FREE.contains(&name.as_str()) {
                    assert!(*expected > 0.0, "{case}: {name} has no NULLs");
                }
            }
            // The next page reads the follow-up's exact fractions from the stats cache.
            let mut next = body.clone();
            next["page"] = 2.into();
            assert_eq!(
                fractions(&json_page(&engine, &target, &next)),
                followed,
                "{case}"
            );
        }
    }
}

/// The NULL fixture's filtered first page on the dataset route and on `/sql`, at 8 and 52
/// columns: each within `PAGE_CAP_MS` and the 52-column page within 2x of the 8-column one. One
/// untimed JSON page per route first checks that the fractions are pending, not measured.
fn filtered_null_pages_by_width() -> Table {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut table = Table::default();
    for source in null_sources() {
        for (engine, target, _) in routes(source) {
            let page = json_page(&engine, &target, &first_page());
            assert_pending(&page, &format!("{} {target:?}", source.node));
        }
    }
    for sql_view in [false, true] {
        let (narrow, wide) = interleaved_nulls(|source| {
            if sql_view {
                timed_sql_page(&runtime, &source.view_node, &source.view_sql, first_page())
            } else {
                timed_dataset_page(source, &first_page())
            }
        });
        let route = if sql_view { "/sql" } else { "dataset" };
        let step = format!("NULL fixture, {route}, filtered, unsorted: first page");
        table.add(&format!("{step}, 8 columns"), narrow, Some(PAGE_CAP_MS));
        table.add(
            &format!("{step}, 52 columns (30 VARCHAR)"),
            wide,
            Some(PAGE_CAP_MS),
        );
        table.add(
            &format!("{step}, within 2x"),
            wide,
            Some(narrow.as_secs_f64() * 1000.0 * PAGE_RATIO),
        );
    }
    table
}

/// CI (`QUARK_PERF_WIDTH=ratio`, debug): only the 2x ratio; `=all` adds the 30 ms caps.
#[test]
fn filtered_null_page_costs_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    filtered_null_pages_by_width().finish_widths(&widths);
}

/// The cap and the ratio, idle on the reference Mac in the perf profile (L104, L105).
#[test]
#[ignore = "timings depend on the machine; run idle with --ignored in the perf profile"]
fn filtered_null_pages_at_52_columns_meet_the_30_ms_cap() {
    let _serial = SERIAL.blocking_lock();
    filtered_null_pages_by_width().finish();
}
