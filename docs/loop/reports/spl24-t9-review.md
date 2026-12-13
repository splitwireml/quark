# SPL-24 T9 review: pin tests for deferred fractions on filtered, unsorted pages

**Verdict: ship.** No P1 or P2. The tests are not vacuous, nothing duplicates, and the CI guard is right.

Scope: the uncommitted test diff outside `docs/loop` (`deferred_fractions.rs`, `perf_acceptance/{filtered_nulls.rs, main.rs, nulls.rs}`, `tests/test_ci_supply_chain.py`). No production code changes.

## Check 1: not vacuous (mutation runs in a scratch worktree, now removed)

| Mutant | Change | T9 tests red |
|--|--|--|
| A: revert T2's `filtered` flag | `run_page` and `run_null_fractions` pass `false` for `!request.filters.is_empty()` to `resolve_query`, so filtered, unsorted pages go back to the plain path | 4 of 4: `undeduped_filtered_page_of_at_most_100_matches_stays_inline` (line 311, `id < 101` measured inline), `filtered_null_fixture_page_defers_then_follow_up_matches_inline`, `filtered_null_page_costs_the_same_at_8_and_52_columns` and `filtered_null_pages_at_52_columns_meet_the_30_ms_cap` (all at `assert_pending`: "grp was measured inline") |
| B: pages skip deferral | `stats::load`: `if false && allow_pending …` | 4 of 4, at the same assertions |

The ratio case asserts pending before timing, so it can't pass on an inline page. Mutant A also turned T2's existing `undeduped_filtered_page_defers_…` red, as it should.

## Check 2: no duplication

- `undeduped_filtered_page_of_at_most_100_matches_stays_inline` is the only test of L83's **match** bound (100 inline, 101 pending) on an undeduped filtered page. `deduped_page_of_at_most_100_kept_rows_stays_inline` tests the kept-row bound under dedupe. T2's filtered test uses 4,000 matches. Neither repeats it.
- `filtered_nulls.rs` is the first case on the 2M NULL fixture with a filter that is not a sort or dedupe. It is checked against direct `avg(CASE …)` SQL, not against another page. `source_null_fractions.rs` covers sorted pages, a column redefined by a View, and profile reuse across filters. None of these overlap.

## Check 3: CI ratio case and guard

`filtered_null_page_costs_the_same_at_8_and_52_columns` matches the CI step's filter `the_same_at_8_and_52_columns` (`ci.yml:48`, `QUARK_PERF_WIDTH: ratio`). A grep finds exactly 11 `^fn \w*the_same_at_8_and_52_columns(` cases, so `>= 11` is the right floor.

## Findings

- **P3-1: ratio margin.** Debug ratio here was 1.57× (dataset) and 1.56× (`/sql`), against a 2× cap; the tests report saw 1.60×. That is the thinnest margin of the width cases, so watch it on CI's runner. No change needed now.
- **P3-2: exact f64 equality** between `run_null_fractions` and the hand-written `avg(CASE WHEN … THEN 1.0 ELSE 0.0 END)` (`filtered_nulls.rs`, the `assert_eq!(fraction.as_f64(), Some(*expected))` loop). It passes today because both run the same aggregate. If the production query ever switches to `count(*) FILTER / count(*)`, the last bit could differ and this would fail with no real regression. Optional: compare within 1e-12.
- **P3-3, process note for later reviewers:** sharing `CARGO_TARGET_DIR` between a mutant worktree and the main tree let cargo reuse the mutant's `quark-core` build in the main tree, which showed false reds. Touching the mutated source files forced a rebuild. Use a separate target dir, or touch the files afterwards.

## Gate (the tests report's list, run after the rebuild)

- `gate.sh quick undeduped_filtered_page_of_at_most_100_matches_stays_inline filtered_null`: **PASSED**
- `deferred_fractions`: 11 passed
- Ratio (`QUARK_PERF_WIDTH=ratio`): 1 passed (5.96 ≤ 7.58 ms; 6.68 ≤ 8.57 ms)
- Ignored pair: 2 passed (52 columns, debug, under load: dataset 16.68 ms, `/sql` 12.50 ms, cap 30 ms)
- `pytest tests/test_ci_supply_chain.py -k width`: 3 passed
