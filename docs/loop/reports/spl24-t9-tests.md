# SPL-24 T9 tests: deferred null fractions on filtered, unsorted pages

**T9 is covered by T1 and T2.** Every test below is green against HEAD (4eceb98); no production logic changed (L118: T9 shrinks to committing these as a pin).

## Tests, against HEAD

| Test | File | Result | Why |
|--|--|--|--|
| `undeduped_filtered_page_of_at_most_100_matches_stays_inline` | `tests/deferred_fractions.rs` | green | L83's match bound on a 150k target, dataset and `/sql`: `id < 100` (100 matches) is measured inline (`n`, `n100` 0.25; `id` 0.0); `id < 101` is pending. `stats.rs` defers only when `total_rows > 100`. |
| `filtered_null_fixture_page_defers_then_follow_up_matches_inline` (`#[ignore]`, needs the 2M sources) | `tests/perf_acceptance/filtered_nulls.rs` | green, 16.5 s debug | 2M NULL fixture, 8 and 52 columns, dataset and `/sql`, `id >= 500000`, unsorted, undeduped: page has 1.5M rows, `null` for every nullable column, 0.0 for `id` and `sku`. `run_null_fractions` returns, column for column, exactly the `avg(CASE WHEN c IS NULL …)` measured directly over the same rows (every nullable one > 0), and page 2 reads those exact values from the stats cache. |
| `filtered_null_page_costs_the_same_at_8_and_52_columns` (CI, `QUARK_PERF_WIDTH=ratio`) | same | green | Debug: dataset 3.79 → 6.08 ms (1.60×), `/sql` 4.25 → 6.66 ms (1.57×), cap 2×. Before timing, one untimed JSON page per source and route asserts the fractions are pending, so the ratio can't pass on an inline page. |
| `filtered_null_pages_at_52_columns_meet_the_30_ms_cap` (`#[ignore]`) | same | green in debug | 52 columns: dataset 5.99 ms, `/sql` 6.59 ms, cap 30 ms. Far below 30 ms in debug, so no perf-profile build was made (brief, disk rule). |

**Skipped as already covered** by `undeduped_filtered_page_defers_fractions_then_follow_up_matches_inline` (T2): pending-then-exact on the 150k fixture and the target bound (a 100,000-row target stays inline and equals the follow-up).

**Guard:** `tests/test_ci_supply_chain.py` now requires at least 11 width cases (was 10); the new case matches the CI filter `the_same_at_8_and_52_columns`. `nulls.rs`' `interleaved_nulls` became `pub(super)` for reuse; `main.rs` lists the new module.

**Ratio margin:** 1.6× in debug against a 2× cap. Worth watching on CI's runner; the 30 ms cap has a 5× margin.

## Gate list

```sh
docs/loop/gate.sh quick undeduped_filtered_page_of_at_most_100_matches_stays_inline filtered_null
cargo test -p quark-core --locked --test deferred_fractions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance filtered_null_page_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
cargo test -p quark-core --locked --test perf_acceptance -- --ignored --nocapture --test-threads 1 filtered_null_fixture_page_defers_then_follow_up_matches_inline filtered_null_pages_at_52_columns_meet_the_30_ms_cap
uv run pytest -q tests/test_ci_supply_chain.py -k width
```

All five passed here: quick gate (build, fmt, clippy) PASSED; `deferred_fractions` 11 passed; ratio 1 passed; ignored pair passed in debug; pytest 3 passed. Files changed: `crates/quark-core/tests/deferred_fractions.rs`, `crates/quark-core/tests/perf_acceptance/{filtered_nulls.rs (new), main.rs, nulls.rs}`, `tests/test_ci_supply_chain.py`. Nothing committed; no scratch files left.
