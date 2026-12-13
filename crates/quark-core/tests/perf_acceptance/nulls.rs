//! Deduped pages over NULLs cost the same at 8 and 52 columns (SPL-22 T3, plan case 3a).
// The NULL fixture's first page, deduped on `grp`, keeps 51 rows. Over DuckDB's default threshold
// of 50 keys, the rowid fetch reads every payload column; at 1000 (ledger L85 Q4) it reads only
// its own rowids. The width case runs once `QUARK_PERF_WIDTH` is set (see `widths`): its 52-column
// page may take at most 1.5x the 8-column one.
// clippy.toml allows unwrap only inside `#[test]` fns; the helpers below are test code too.

use super::dedupe::{PAGE_CAP_MS, Source, above, add_widths, deduped, sources, timed_sql_page};
use super::spl22_baseline::null_sources;
use super::*;

/// Runs per width, as `dedupe`'s width comparisons (L88): one warm-up each, then seven rounds that
/// alternate the widths.
const WIDTH_RUNS: usize = 7;

/// The 8- and 52-column medians of `run` over the NULL fixture's pair of sources.
pub(super) fn interleaved_nulls(mut run: impl FnMut(&Source) -> Duration) -> (Duration, Duration) {
    let [narrow, wide] = null_sources();
    run(narrow);
    run(wide);
    let mut samples = (Vec::new(), Vec::new());
    for _ in 0..WIDTH_RUNS {
        samples.0.push(run(narrow));
        samples.1.push(run(wide));
    }
    (median(samples.0), median(samples.1))
}

#[test]
fn null_fixture_fetch_costs_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pages = interleaved_nulls(|source| {
        timed_sql_page(
            &runtime,
            &source.view_node,
            &source.view_sql,
            deduped("grp", "price", above(0)),
        )
    });
    let mut table = Table::default();
    add_widths(
        &mut table,
        "NULL fixture, dedupe on grp: first page",
        pages,
        PAGE_CAP_MS,
    );
    table.finish_widths(&widths);
}

/// Times the null-fraction follow-up for the page `body` asks for: `POST /sql/null-fractions`.
fn timed_follow_up(runtime: &tokio::runtime::Runtime, source: &Source, body: Value) -> Duration {
    let mut body = body;
    body["sql"] = source.view_sql.clone().into();
    let uri = format!("/api/nodes/{}/sql/null-fractions", source.view_node);
    runtime.block_on(timed(
        &sources().app,
        "POST",
        &uri,
        Some(body),
        "application/json",
    ))
}

// SPL-22 T4 (plan 3b): deduped on `sku` the page keeps ~2M rows, so its fractions are deferred and
// the page is count plus fetch; on `grp` it keeps 51 and stays inline. Measured at HEAD 1fd2d12
// before T4: `sku` 112-132 -> 258-269 ms (2.0-2.3x), `grp` 76 -> 102 ms (1.34x). The follow-up's
// time is recorded, not capped: it still grows with width (plan section 4).
#[test]
fn deduped_view_with_nulls_costs_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut table = Table::default();
    for key in ["sku", "grp"] {
        let pages = interleaved_nulls(|source| {
            timed_sql_page(
                &runtime,
                &source.view_node,
                &source.view_sql,
                deduped(key, "price", above(0)),
            )
        });
        let step = format!("NULL fixture, dedupe on {key}: first page");
        add_widths(&mut table, &step, pages, PAGE_CAP_MS);
    }
    let (narrow, wide) = interleaved_nulls(|source| {
        timed_follow_up(&runtime, source, deduped("sku", "price", above(0)))
    });
    table.add(
        "NULL fixture, dedupe on sku: follow-up, 8 columns",
        narrow,
        None,
    );
    table.add(
        "NULL fixture, dedupe on sku: follow-up, 52 columns",
        wide,
        None,
    );
    table.finish_widths(&widths);
}
