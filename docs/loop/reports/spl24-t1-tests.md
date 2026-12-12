# SPL-24 T1 red tests: rowid-route pages skip NULL-free source columns

spl24-t1-tests, 2026-12-12. Plan `docs/perf/spl24-plan.md` R1/T1; L104, L105. No production code changed.

## Tests

| Test | File | Today | Why |
|--|--|--|--|
| `sorted_page_reports_source_fractions_and_measures_only_nullable_columns` | `crates/quark-core/tests/source_null_fractions.rs` (new) | **red** | Fractions match today's (n 0.25, id/k/price 0.0) on the dataset route and on `/sql`. Fails on the captured SQL: the null-fraction query still averages `"id" IS NULL`, `"k"`, `"price"`. Both targets were checked red separately. |
| `view_that_redefines_a_column_under_its_name_still_measures_it` | same | green (guard) | `SELECT id, k, n, NULLIF(price, 0) AS price FROM main.t`, sorted: `price` is 0.1 and its column is measured. It guards against T1 using the raw cache's 0.0 for `price`. It should stay green. |
| `sorted::sorted_page_stats_cost_the_same_at_8_and_52_columns` | `tests/perf_acceptance/sorted.rs` | **red** (debug, `QUARK_PERF_WIDTH=ratio`) | 52/8 is at most 2×. Measured: dataset 12.0 → 104.4 ms (8.7×), `/sql` 12.1 → 103.5 ms (8.6×). This is CI's width case. With `=all` it also enforces the 30 ms caps. |
| `sorted::sorted_pages_at_52_columns_meet_the_30_ms_cap` | same, `#[ignore]` | **red** | Caps of 30 ms at each width, plus the 2× ratio. In debug, 52 columns took 103.6 and 102.5 ms, so it missed for the timing reason and not because of setup. I didn't run it in the perf profile (disk rule; DuckDB is opt-level 3 in debug either way, and the plan has the perf figures 111.4 and 109.0). |

**Captured SQL.** The fixture's connection runs `CALL enable_logging('QueryLog')`. The test reads `duckdb_logs` and selects queries containing `IS NULL THEN 1.0` (`compute_stats`'s shape). After T1, `source_stats` uses `count("col")`, so it is not mistaken for measuring.

**Width case.** Pages are sorted by `grp` (ties), with `by_group(1)`'s fresh filter, on the `dedupe` no-NULL 8- and 52-column fixtures, with interleaved medians.

## Harness changes (test code)

- `main.rs` `is_ratio` also keeps steps ending `within 2x` in ratio mode.
- `tests/test_ci_supply_chain.py`: the width-case guard now expects at least **9** cases (it was 8). With 9, renaming `cell_edits.rs` left 8, so `test_width_ratio_guard_rejects_unmatched_cases[cell_edits.rs]` stopped failing as it should. All 3 width guard tests pass.

## Notes for the code worker

- `sort_stats.rs` asserts `count_queries == 1` on a prewarmed sorted page. Its first request is unsorted, which means no `rowid_table` and no source. That stays at 1 if the source stats query is only added on rowid routes and the later sorted pages hit the stats cache. Keep it green.
- T1 adds a `source_stats` query, which bumps `count_queries` by one, the first time on each engine.

## Gate list

```
docs/loop/gate.sh quick source_null_fractions sort_stats deferred_fractions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest -q tests/test_ci_supply_chain.py -k width
```

`gate.sh quick` runs without `QUARK_PERF_WIDTH`, so width cases skip and pass silently there. That is why the second command is needed.

Perf, idle on this Mac (L104/L105). Build `--profile perf`, run from `crates/quark-core`, and delete `target/perf` afterwards:

```
cargo test --profile perf -p quark-core --test perf_acceptance --no-run
../../target/perf/deps/perf_acceptance-* --ignored --nocapture --test-threads=1 sorted_pages_at_52_columns_meet_the_30_ms_cap
QUARK_PERF_WIDTH=all ../../target/perf/deps/perf_acceptance-* --nocapture --test-threads=1 sorted_page_stats_cost_the_same_at_8_and_52_columns
```

fmt and clippy (`-p quark-core --all-targets -D warnings`) are clean.
