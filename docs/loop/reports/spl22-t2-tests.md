# SPL-22 T2 tests: cell-edit numbering as source position (1A)

Worker: `spl22-t2-tests`, 2026-12-12. Contract: plan Case 1 (1A) and T2, L85, L88. No production logic changed.

## Red tests

**`crates/quark-core/tests/cell_edit_routes.rs`** (new; in-memory engine, attached `cache_<hash>`, 3,000 rows, as `macro_routes.rs`). `edit()` mirrors `buildCellEditSql`; the numbering path puts a no-op `LIMIT` under the change.

| Test | Covers | Now |
|--|--|--|
| `cell_edits_take_the_rowid_route` | an edit, two stacked edits, edit then formula, formula then edit | RED (all four generic) |
| `edited_views_keep_the_numbered_rows_on_the_rowid_route` | the four changes: rowid route + pages equal the numbering path (grp/price, sku/qty tied p1 and p20, price/id) | RED at the route assert |
| `an_edited_row_that_wins_its_group_is_kept_on_the_rowid_route` | row 1,234 (`id` 1233) raised to 99999.5 is the first kept row, equal to the numbering path | RED at the route assert |
| `numbering_over_a_filter_sort_limit_group_or_distinct_stays_generic` | numbering over WHERE, ORDER BY, LIMIT, GROUP BY, DISTINCT | green guard |
| `other_windows_stay_generic` | `OVER (ORDER BY …)`, `OVER (PARTITION BY …)`, `rank() OVER ()`, `count(*) OVER ()` | green guard |

With the route asserts removed (scratch copy, deleted), every parity and edited-row assertion already passes on the generic path, so the code worker only has to change the route.

**`crates/quark-core/tests/perf_acceptance/cell_edits.rs`** (new; 2M rows, 8 and 52 columns):
- `cell_edited_views_cost_the_same_at_8_and_52_columns` (width, behind `QUARK_PERF_WIDTH`): an edit on grp and on sku, two stacked edits, formula then edit. RED: pages 8 → 52 = 418–425 → 2,860–2,910 ms (6.8–7.0×); counts pass.
- `cell_edited_views_keep_the_same_rows_on_the_fast_and_the_numbering_path` (ignored, 2M parity): the four changes, rowid route + pages equal. RED at the route assert (`an edit`).
- `an_edited_row_that_wins_its_group_is_kept_at_2m_rows` (ignored): the edited row is the first kept row. RED at the route assert.

Existing pytest (`tests/test_backend.py -k "dedupe or deduped"`, includes `…_first_row_over_every_row` with a cell edit): 13 passed on Python and on Rust.

## Harness (L88 P2-2, P2-3)

- `dedupe.rs::interleaved`: one warm-up per width, then 7 rounds alternating 8 and 52 columns, median of each. `add_width_case`, `deduped_view_costs_…` and all of `sorted.rs`'s width timings use it (`median_of`, 5 runs, remains for the single-width selective case and the baseline).
- `widths()` now returns `Option<Widths>` and prints the skip line; `Table::finish_widths` drops every target but the 52/8 ratios (`within 1.5x`, `relative width <=1.2x`) in `ratio` mode. `macros.rs` uses both.
- `deduped_view_…`, `deduped_sql_route_…`, `deduped_changed_view_…` and `sorted_view_with_ties_…` are no longer `#[ignore]`d; they skip unless `QUARK_PERF_WIDTH` is set. No assertion was removed or loosened; `ratio` mode only applies to CI, as L85 Q1 ruled.
- CI: the macOS step is now "Check dedupe and sort width ratios", filter `the_same_at_8_and_52_columns` (all six width cases). `tests/test_ci_supply_chain.py`'s pinned test is renamed `test_width_ratios_run_only_on_macos_core` and pins the new `run:` string. 56 passed.
- Ratio run of the five existing width cases, this Mac, debug: all pass, 120 s. With the cell-edit case the CI step will take about 3 min.

## Files

New: `crates/quark-core/tests/cell_edit_routes.rs`, `crates/quark-core/tests/perf_acceptance/cell_edits.rs`. Changed: `perf_acceptance/{main,dedupe,sorted,macros}.rs`, `.github/workflows/ci.yml`, `tests/test_ci_supply_chain.py`.

## Gate list

```sh
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
docs/loop/gate.sh quick cell_edits_take_the_rowid_route edited_views_keep_the_numbered_rows_on_the_rowid_route an_edited_row_that_wins_its_group_is_kept_on_the_rowid_route numbering_over_a_filter_sort_limit_group_or_distinct_stays_generic other_windows_stay_generic six_macro_formulas_take_the_rowid_route list_literal_macro_formula
QUARK_PERF_WIDTH=all cargo test -p quark-core --locked --test perf_acceptance cell_edited_views_cost_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
cargo test -p quark-core --locked --test perf_acceptance cell_edit -- --ignored --nocapture --test-threads 1
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest tests/test_ci_supply_chain.py -q
uv run pytest tests/test_backend.py -q -k "dedupe or deduped"
QUARK_TEST_BACKEND=rust uv run pytest tests/test_backend.py -q -k "dedupe or deduped"
```

The `cell_edit` ignored filter also matches the record-only `spl22_baseline::spl22_case1_cell_edit` (about 1 min); it passes either way.

Current state: quick gate passes on the two green guards (fmt, clippy, architecture). Run unswitched, `perf_acceptance` skips all six width cases (6 passed, 19 ignored).

## Notes for the code worker

- The two-stacked-edits case puts a `*` level over a `*` level, so a second `rowid` column must not be added (plan T2).
- `formula then edit` numbers over a formula View, and `edit then formula` puts a formula over an edit. Both have to be row-wise chains back to the cache.
