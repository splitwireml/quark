# SPL-24 T1 code: rowid-route pages skip NULL-free source columns

spl24-t1-code, 2026-12-12. Brief `docs/loop/briefs/spl24-t1-code.md`; plan R1/T1; binding L104/L105.

## Change

`crates/quark-core/src/features/pages/service/stats.rs` now loads cached source stats whenever `resolved.rowid_table` exists, including undeduped sorted pages. `compute_stats` consequently measures only columns whose projected source can contain NULLs. The existing stats-cache early return still avoids source profiling on a prewarmed page.

This reuses the dedupe path's source relation and cache key. `relation/target/projection.rs` already carries rowids through eligible projections, so their source profile includes replacement expressions; unsupported projections retain the generic path. There is no new source-column mapping. The same-name `NULLIF(price, 0) AS price` guard remains green and reports 0.1, while the mixed-NULL fixture reports n = 0.25 and id/k/price = 0.0. Captured SQL confirms NULL-free columns are omitted from the measuring query on both dataset and `/sql` routes.

The now-unused request parameter is named `_request`, preserving the existing function signature and keeping production edits within the brief's named file. Python fractions are unchanged; `backend/app.py` needs no change.

Four existing unit tests expected one initial stats query on a sorted physical-table route. The source profile adds a query, as the tester report anticipates. Their expectations now require exactly two, with an additional assertion immediately after the first request and unchanged counts after subsequent requests. Row/value and result-cache assertions remain intact. The supplied acceptance tests were not edited.

## Debug width timings

Same local Mac, debug profile, DuckDB already at opt-level 3; existing 2M-row no-NULL fixtures, interleaved medians, first page sorted by `grp`, fresh filters. These are debug observations, not perf-profile acceptance. No other worker-started test/build was running when the T1 after-case measured; the corrected quick gate had finished earlier in the nine-case sweep.

| Route | Before 8 cols (ms) | Before 52 cols (ms) | Before ratio | After 8 cols (ms) | After 52 cols (ms) | After ratio |
|--|--:|--:|--:|--:|--:|--:|
| Dataset | 11.64 | 102.46 | 8.80x | 5.04 | 7.21 | 1.43x |
| `/sql` | 11.85 | 102.54 | 8.65x | 5.42 | 7.86 | 1.45x |

Before: `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance sorted_page_stats_cost_the_same_at_8_and_52_columns -- --nocapture --test-threads 1` failed both 2x gates (exit 101). The source-fraction test binary also reproduced RED, with the redefinition guard GREEN.

After: the required broader command below passed all nine cases, including T1. Its run took 140.88 s. No test thresholds were changed.

## Gates

Every Cargo invocation used rustup first on PATH and `CARGO_INCREMENTAL=0`.

The tester report's exact command `docs/loop/gate.sh quick source_null_fractions sort_stats deferred_fractions` was run. Fmt, workspace/all-targets clippy with warnings denied, and architecture passed, but the command exited 1: `source_null_fractions` is a test-binary name, not a test-name filter, so it matched zero tests. The gate correctly rejected that. This is a command-list error, not a passing test result.

Equivalent corrected checks, all **PASS**:

```sh
cargo test -p quark-core --locked --test source_null_fractions --test sort_stats --test deferred_fractions
docs/loop/gate.sh quick features::pages::service::tests sorted_page_reports_source_fractions_and_measures_only_nullable_columns view_that_redefines_a_column_under_its_name_still_measures_it cached_dataset_sort_reuses_prewarmed_stats cached_sql_sort_reuses_prewarmed_stats deferred_fractions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest -q tests/test_ci_supply_chain.py -k width
cargo test -p quark-core --locked
git diff --check
```

- Focused binaries: 2 source-fraction tests, 2 sort-stats tests, 9 deferred-fraction tests passed.
- Final corrected quick gate: fmt, clippy, all 11 architecture tests, page-service unit tests and named regressions passed.
- Width sweep: 9 passed, 0 failed.
- Python width guards: 3 passed, 58 deselected.
- Full core suite: exit 0; unit tests 556 passed, 1 ignored; all integration binaries and doc-tests passed. The initial full-suite attempt exposed the four obsolete counter expectations described above; the final full-suite run includes their fixes.

## Scope and limits

Only production `stats.rs`, its two existing unit-test files, and this report were edited by this worker. Existing tester changes and other dirty files were preserved. No commits, branches, dependencies, agents, or live operations were created. Perf-profile commands and ignored timing-cap tests were excluded as instructed; those acceptance caps remain unverified here. Disk stayed above the 8 GiB floor (17 GiB initially, 16 GiB at completion); no release/perf build or session scratch files were created.
