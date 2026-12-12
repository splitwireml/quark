# SPL-22 T2 code: cell-edit source positions

Worker: `spl22-t2-code`, 2026-12-12. Contract: `spl22-t2-code.md`, `_rules.md`, plan Case 1 option 1A / T2, ledger L85 and L88.

Status: PASS for the requested local gates; ready for the parent-owned independent review.

## Implementation

Split expression classification into `relation/target/projection/expressions.rs`; both production files are below 250 lines. The classifier accepts plain, unqualified stars at subquery levels and only the default `row_number() OVER ()` window: no arguments, partition, ordering, filter, distinct, null treatment or nondefault frame/exclusion. It still requires the entire chain back to a cached source to be row-wise, filter-free, and free of modifiers, grouping, CTEs, HAVING, QUALIFY and sampling. Unsupported expressions and windows stay generic.

After classification succeeds, rewrite accepted windows to the parser-produced `rowid + 1` expression, preserving the window alias. Carry the cache rowid once: a level containing a plain star already carries it and gets no extra column. The existing SQL roundtrip and exact visible-schema check remain in place.

No frontend or Python production changes, dependencies, commits, branch switches or child agents. No test was edited, weakened or removed by this worker. The T2 tests worker's harness/CI changes were preserved.

## Files

This worker:

- `crates/quark-core/src/relation/target/projection.rs`
- `crates/quark-core/src/relation/target/projection/expressions.rs` (new)
- `docs/loop/reports/spl22-t2-code.md` (this report)

Existing T2 test/harness changes verified with this implementation:

- `crates/quark-core/tests/cell_edit_routes.rs` (new)
- `crates/quark-core/tests/perf_acceptance/cell_edits.rs` (new)
- `crates/quark-core/tests/perf_acceptance/{main,dedupe,macros,sorted}.rs`
- `.github/workflows/ci.yml`
- `tests/test_ci_supply_chain.py`

The parent-owned worker log and briefs were not edited.

## Checks

All cargo commands use rustup first on PATH and `CARGO_INCREMENTAL=0`. Builds/tests use debug mode and `--locked`.

- PASS: `docs/loop/gate.sh quick cell_edits_take_the_rowid_route edited_views_keep_the_numbered_rows_on_the_rowid_route an_edited_row_that_wins_its_group_is_kept_on_the_rowid_route numbering_over_a_filter_sort_limit_group_or_distinct_stays_generic other_windows_stay_generic six_macro_formulas_take_the_rowid_route list_literal_macro_formula`. Includes fmt, workspace/all-targets clippy, 11 architecture tests, all named positive/negative route/parity guards.
- PASS: `uv run pytest tests/test_ci_supply_chain.py -q`: 56 passed.
- PASS: `uv run pytest tests/test_backend.py -q -k "dedupe or deduped"`: 13 passed, 133 deselected.
- PASS: same selection with `QUARK_TEST_BACKEND=rust`: 13 passed, 133 deselected; the debug dev-server binary was rebuilt after the production edit.
- PASS: `cargo test -p quark-core --locked`: 615 passed, 0 failed, 20 ignored, across 19 test/doc-test executables.
- PASS: `cargo test -p quark-core --locked --test perf_acceptance cell_edited_views_keep_the_same_rows_on_the_fast_and_the_numbering_path -- --ignored --nocapture --test-threads 1`: 2M-row parity for all four edit/formula combinations, including tied sorts and deep pages.
- PASS: `cargo test -p quark-core --locked --test perf_acceptance an_edited_row_that_wins_its_group_is_kept_at_2m_rows -- --ignored --nocapture --test-threads 1`: winning edit at 2M rows.
- PASS: `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1`: all six width cases passed (122.75 s).
- PASS: same six width cases with `QUARK_PERF_WIDTH=all`: 6 passed (122.90 s), caps and ratios enforced.
- PASS: matching record-only before and after baseline, `cargo test -p quark-core --locked --test perf_acceptance spl22_case1_cell_edit -- --ignored --nocapture --test-threads 1`.
- PASS: `uv run pytest tests/test_backend.py -q`: 142 passed, 4 skipped (13.75 s).
- PASS: `QUARK_TEST_BACKEND=rust uv run pytest tests/test_backend.py -q`: 125 passed, 21 skipped (13.07 s).
- PASS: `git diff --check`.

## Timings

Before: record-only `spl22_baseline::spl22_case1_cell_edit`, this worker's initial binary, 2M rows, debug. A quick-gate compilation overlapped part of the before run; its sku page measurement was noisier than the tests worker's 2,860–2,910 ms wide-page baseline. After: the same record-only case, with no concurrent test/build job from this worker (20.93 s, PASS). Both deduped edits now report `rowid/rowid` at the two widths; they previously reported `generic/generic`.

| Cell edit, dedupe | Step | Before 8 / 52 columns (ms) | After 8 / 52 columns (ms) |
|--|--|--|--|
| grp | count | 68.2 / 80.9 | 42.9 / 45.4 |
| grp | count + null fractions | 205.8 / 1418.4 | 43.5 / 44.1 |
| grp | page | 414.1 / 2858.7 | 77.8 / 89.9 |
| sku | count | 97.5 / 141.9 | 64.3 / 66.8 |
| sku | count + null fractions | 195.2 / 1460.2 | 64.9 / 70.3 |
| sku | page | 411.6 / 4437.8 | 108.3 / 141.6 |

The required width gate uses the tests worker's L88 harness: one warm-up per width, seven interleaved rounds and each width's median. Both `QUARK_PERF_WIDTH=ratio` and `=all` run all six cases using `the_same_at_8_and_52_columns`; ratio mode enforces width ratios, all mode also enforces caps.

Cap-mode cell-edit medians (seven interleaved rounds):

| Change / dedupe | Count 8 / 52 (ms) | Page 8 / 52 (ms) | Page width ratio |
|--|--|--|--|
| One edit / grp | 44.10 / 46.75 | 80.77 / 91.94 | 1.14x |
| One edit / sku | 66.42 / 68.83 | 120.27 / 140.25 | 1.17x |
| Two edits / grp | 44.16 / 47.37 | 81.82 / 97.00 | 1.19x |
| Formula then edit / grp | 44.43 / 46.92 | 80.94 / 94.48 | 1.17x |

All four satisfy count <=100 ms, page <=300 ms and width <=1.5x. The record-only no-dedupe edit remains width-dependent (page 63.5 / 563.4 ms; stats 47.9 / 512.1 ms); undeduped fraction work is outside T2's scope.

## Limits

T5 and edits whose numbering is over controls remain deferred/generic under the accepted plan. No full gate, release build, frontend or live/browser checks were requested or run. This is local debug evidence, not a live deployment claim.

## Production snapshot

- `crates/quark-core/src/relation/target/projection.rs`: 170 lines, SHA-256 `be9c50245c58bdf0a0e0bb628d0dc8847c75b6296d68146d3e518c64a22d4d2e`.
- `crates/quark-core/src/relation/target/projection/expressions.rs`: 128 lines, SHA-256 `f72c96def8dab39793316a9b536e7fd957a6076c35dc7d0aab2f6c3b4305bc1e`.

Session scratch logs and the regenerated 1.1 GiB dedupe fixture were removed after recording the results above.
