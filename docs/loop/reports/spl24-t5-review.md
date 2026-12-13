# SPL-24 T5 review: two-phase workbook measure

Worker `spl24-t5-review`, 2026-12-12. Brief `docs/loop/briefs/spl24-t5-review.md`. Scope: the uncommitted diff outside `docs/loop`, untracked tests included. Read-only; the scratch worktree is removed.

**Verdict: `ship`.** No P1 or P2. Two P3s, neither blocking.

## Findings

### P3-1. Phase 2 still runs for empty columns (optional perf)
`measure` sends every `Declared::Other` column below 0.9 numeric to phase 2. That includes columns with `filled == 0`, whose numeric ratio is NULL. For those columns phase 2 can only return `date = None`, `timestamp = None` and `has_time = false`. `Ratios::default()` already holds exactly those values. On the 4,096-column sparse sheet, 4,094 columns are empty, so phase 2 binds 256 queries that can't change any result.
- **Failure scenario:** none for correctness. It's wasted time: a sparse wide sheet pays for a second full pass of binding.
- **Measured** in the scratch worktree, debug, whole `wide_sheet_confirm` binary, run twice each: 1.67 s and 1.60 s today; 1.27 s and 1.17 s with `&& ratio.filled > 0` added to the phase-2 filter. All 20 `workbook_import::tests`, including the differential below, stay green with the change.
- **Suggestion:** add `&& ratio.filled > 0` to the filter, if the orchestrator wants the extra ~25 % on sparse sheets. It's one condition and exact. It's not needed for the caps, which T5 already meets.

### P3-2. Stale "today" comment in the CI test
`crates/quark-core/tests/wide_sheet_confirm.rs:3` says "Today `measure` binds 64-column batches". That was true when the tests were written; after T5 it's 16. `perf_acceptance/workbook_measure.rs:1-3` gives the pre-T5 timings as "today", which reads as a baseline, so it's acceptable. Suggested fix: reword line 3 to "Before T5, `measure` bound 64-column batches…".

## Checks

### 1. Types unchanged
**Reading the code.** `column_expression` reads `date`, `timestamp` and `has_time` only in the `Declared::Other` arms after the numeric arm (`is_enough(numeric)`). Phase 2 runs for exactly that complement: `Declared::Other && !numeric.is_some_and(>= CAST_SHARE)`. The same `CAST_SHARE` and the same `>=` are used as in `column_expression`. Python's `_xlsx_table` (`backend/app.py:487-505`) has the same order: declared DATE/TIMESTAMP/TIME, then numeric ≥ 0.9, then timestamp ≥ 0.9 with time, then date ≥ 0.9, then text. Skipping phase 2 for `Timestamp` and `Time` declarations is harmless, because those arms ignore the ratios. Phase 1 still measures `has_fraction` for every column, so `Declared::Date` keeps its serial/fraction rule. The DATE and TIMESTAMP ratio SQL is the old SQL, with one change: the `NULLIF(COUNT…, 0)` denominator is now the literal `NULLIF(<phase-1 count>, 0)`. The count comes from the same unchanged stage table, so its value is the same. `filled = 0` gives NULL, as before.

**Scratch differential** (in a detached worktree, test module `review_diff`; it has been deleted). The HEAD one-phase `measure` (64-column batches, five measures) and the new `measure` both ran on the same staged table. For every column the check compared:
- the `column_expression` string, which is the type and the cast;
- `numeric` and `has_fraction`, `numeric` compared bit for bit as `f64`;
- for phase-2 columns, `date`, `timestamp` (bit for bit) and `has_time`.

The data came in three sets:
- **Random:** 250 sheets, 5,053 columns, from a seeded LCG. Each sheet is 1 to 40 columns wide with 0 to 29 rows. There are 20 cell kinds: numbers (whole and fractional), integer text, fraction text, `"  12  "`, `"7e3"`, date text, timestamp text with a space or a `T`, `"03/05/2024"`, words, whitespace-only, `""`, booleans, serials stored as numbers (45000+), date-styled, timestamp-styled and time-styled cells (which give declared `Date`, `Timestamp` and `Time`), and `"x 1:"`, which matches the time regex without being a timestamp. Columns are fully random, one kind, or one kind with exactly `rows/10` or `rows/10 + 1` of another kind, to land on the 0.9 edge. Coverage: 21 columns with a ratio of exactly 0.9, 240 just under it (0.85 to 0.9), 483 with a NULL numeric ratio (empty or all blank), 728 declared, 298 typed TIMESTAMP and 139 typed DATE from text.
- **Exact edges:** numeric 9/10 = 0.9 and 899/1000; date 9/10 and 899/1000; timestamp 9/10; whitespace and `""` only; integer text with a fraction (`1`, `2.5`, `3`); serials as text; a header-only column.
- **Batch boundaries:** widths 1, 15, 16, 17, 31, 32, 33, 48, 64 and 65. Each width ran in three patterns: all date text (every column in phase 2), all numbers (phase 2 skipped entirely) and a 1-in-3 mix. Every column got its ratios. Numeric columns kept `date = None`, and date columns got `date = 1.0`.

**Result: all three sets are identical between old and new.** Within the mixes generated, declared-date columns mixed with text or numbers, and dates stored as numbers (`Other`, numeric 1.0, DOUBLE), keep their old types. The differential itself was checked: with the phase-2 cut-off moved to 0.5 it fails, on `h3` and on `num0899`.

### 2. Batches
- Phase 1 runs `columns.chunks(16)` and extends the results in order, so it can't drop a column.
- Phase 2 runs `temporal.chunks(16)` over `(index, name)` pairs and writes results back by the original index. Its offsets (`offset * 3`) match the three select items per column.
- An empty `temporal` skips phase 2 without a query. That covers the all-numeric case in the boundary test, and the declared-only columns in `kinds_sheet`.
- The boundary widths above, plus the tester's 200-column non-contiguous check, confirm it.

### 3. SPL-23 hardening
The production diff touches `measure`, `measure_batch`, `measure_sql`, the new `ratio_sql` and `Ratios` only. Unchanged:
- the `memory_limit` (`'1GiB'`) and the spill settings in `import_connection`;
- `stage_sheet` and `workbook.rs`: the width cap, the `CELL_TEXT` budget and the pre-scan;
- the `build` error path (`?` then `remove_partial`);
- the `IMPORTING` lock.

Errors from both phases go out through `?` exactly as before. The `budget` and `threshold` test modules are untouched and pass in the library run.

### 4. Tests aren't vacuous (scratch worktree, then removed)
| Mutation | Goes red |
|--|--|
| `MEASURE_BATCH_COLUMNS = 64` | `measure_batches_hold_at_most_16_columns` ("a measure query holds 64 columns") |
| Phase 2 for every column (filter → `true`) | `date_and_timestamp_casts_run_only_for_columns_below_numeric_share_and_not_declared_dates` |
| Phase-2 cut-off at numeric ≥ 0.5 | the same route test (`mixed`, 85 % numeric, no longer cast) |

The type guards stay green under the first two mutations, as they should: those mutations change cost, not results.

## Gate
- `docs/loop/gate.sh quick workbook_import::tests::two_phase sparse_sheet_of_4096_columns_confirms typed_measures_keep_column_order_across_batches typed_tables_follow_python_rules serial_dates_reinterpret_only_when_declared`: **GATE PASSED**. That covers fmt, clippy, the 11 architecture checks, the four `two_phase` tests and every filter.
- `cargo test -p quark-core --locked --test wide_sheet_confirm`: **pass**, 1 test.
- No perf build. The scratch worktree at `/private/tmp/claude-501/s/100396910972/scratchpad/wt` was removed with `git worktree remove` and pruned. It shared `target/`, so the next build of the library test binary in the repo will rebuild `quark-core` once. Disk is still 16 GiB free.
