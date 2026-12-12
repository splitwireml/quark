//! Deduped pages over NULLs cost the same at 8 and 52 columns (SPL-22 T3, plan case 3a).
// The NULL fixture's first page, deduped on `grp`, keeps 51 rows. Over DuckDB's default threshold
// of 50 keys, the rowid fetch reads every payload column; at 1000 (ledger L85 Q4) it reads only
// its own rowids. The width case runs once `QUARK_PERF_WIDTH` is set (see `widths`): its 52-column
// page may take at most 1.5x the 8-column one.
// clippy.toml allows unwrap only inside `#[test]` fns; the helpers below are test code too.

use super::dedupe::{PAGE_CAP_MS, Source, above, add_widths, deduped, timed_sql_page};
use super::spl22_baseline::null_sources;
use super::*;

/// Runs per width, as `dedupe`'s width comparisons (L88): one warm-up each, then seven rounds that
/// alternate the widths.
const WIDTH_RUNS: usize = 7;

/// The 8- and 52-column medians of `run` over the NULL fixture's pair of sources.
fn interleaved_nulls(mut run: impl FnMut(&Source) -> Duration) -> (Duration, Duration) {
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
