//! Filtered, unsorted pages fetch their rows late, by rowid (SPL-24 T2, plan R2).
// Today a filtered page with no sort runs `… LIMIT ? OFFSET ?`, which reads every column of the
// matching rows up to the offset: at offset 1M that is 19.8 -> 264.2 ms at 8 -> 52 columns (13x),
// and the reshape deep page takes 50.0 ms of its 60 ms cap (plan §1, perf profile, idle). The
// width case runs once `QUARK_PERF_WIDTH` is set (see `widths`); the caps are `#[ignore]`.

use super::dedupe::{interleaved, timed_sql_page};
use super::sorted::timed_dataset_page;
use super::*;

const DEEP_PAGE_CAP_MS: f64 = 20.0;
const WIDE_PAGE_CAP_MS: f64 = 30.0;
const WIDE_PAGE_RATIO: f64 = 4.0;

/// Page 10,001 (offset 1M) of 100 rows, unsorted, behind a filter no earlier request used that
/// keeps all 2M rows.
fn at_offset_1m() -> Value {
    let fresh = FRESH.fetch_add(1, Ordering::Relaxed);
    json!({
        "page": 10_001,
        "page_size": 100,
        "filters": [{"column": "id", "operator": ">", "value": -1 - fresh}],
    })
}

/// The filtered page at offset 1M, on the dataset route and on `/sql`, at 8 and 52 columns: each
/// within `WIDE_PAGE_CAP_MS` and the 52-column page within 4x of the 8-column one.
fn filtered_pages_by_width() -> Table {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut table = Table::default();
    for sql_view in [false, true] {
        let (narrow, wide) = interleaved(|source| {
            if sql_view {
                timed_sql_page(
                    &runtime,
                    &source.view_node,
                    &source.view_sql,
                    at_offset_1m(),
                )
            } else {
                timed_dataset_page(source, &at_offset_1m())
            }
        });
        let route = if sql_view { "/sql" } else { "dataset" };
        let step = format!("{route}, filtered, unsorted: page at offset 1,000,000");
        table.add(
            &format!("{step}, 8 columns"),
            narrow,
            Some(WIDE_PAGE_CAP_MS),
        );
        table.add(
            &format!("{step}, 52 columns (30 VARCHAR)"),
            wide,
            Some(WIDE_PAGE_CAP_MS),
        );
        table.add(
            &format!("{step}, within 4x"),
            wide,
            Some(narrow.as_secs_f64() * 1000.0 * WIDE_PAGE_RATIO),
        );
    }
    table
}

/// CI (`QUARK_PERF_WIDTH=ratio`, debug): only the 4x ratio; `=all` adds the 30 ms caps.
#[test]
fn filtered_deep_page_costs_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    filtered_pages_by_width().finish_widths(&widths);
}

/// The caps and the ratio, idle on the reference Mac in the perf profile (L104, L105).
#[test]
#[ignore = "timings depend on the machine; run idle with --ignored in the perf profile"]
fn filtered_pages_at_52_columns_meet_the_30_ms_cap() {
    let _serial = SERIAL.blocking_lock();
    filtered_pages_by_width().finish();
}

/// The reshape deep page (`qty > 10` at offset 1M on the 2M-row CSV's cache) within 20 ms, the
/// median of `RUNS`, each with a filter no earlier request sent. The spec cap stays 60 ms, as
/// `two_million_row_csv_meets_the_targets` checks; 20 ms is T2's target.
#[test]
#[ignore = "timings depend on the machine; run idle with --ignored in the perf profile"]
fn reshape_deep_page_meets_the_20_ms_target() {
    let _serial = SERIAL.blocking_lock();
    let perf = perf();
    let deep = (0..RUNS).map(|_| {
        let mut filters = fresh_filter();
        filters
            .as_array_mut()
            .unwrap()
            .push(json!({"column": "qty", "operator": ">", "value": 10}));
        timed_page(
            &perf.state,
            &perf.dataset,
            &request(10_001, json!({ "filters": filters })),
        )
    });
    let mut table = Table::default();
    table.add(
        "page at offset 1,000,000, qty > 10 (cached)",
        median(deep.collect()),
        Some(DEEP_PAGE_CAP_MS),
    );
    table.finish();
}
