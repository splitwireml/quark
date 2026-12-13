# SPL-24 T1 review fixes

Worker `spl24-t1-fix`, 2026-12-12. Binding scope: brief `docs/loop/briefs/spl24-t1-fix.md` and ledger L106.

## Changes

- **P2-1:** added `undeduped_sorted_page_defers_fractions_then_follow_up_matches_inline` in `deferred_fractions.rs`, reusing its engine, page, follow-up and fraction helpers. Both dataset and SQL routes use a 150,000-row cached fixture, sort by `grp`, and filter to 4,000 rows. Nullable `n`/`n100` are pending, all four NULL-free columns are 0.0, and the follow-up returns exact 0.25 fractions. Its full column metadata matches an inline measurement over a 100,000-row fixture with identical filtered rows. A subsequent page reads the exact metadata. The fixture adds `grp = i % 1000`.
- **P2-2:** the same-name `NULLIF(price, 0) AS price` guard now uses `FROM (SELECT * FROM main.t) AS mutation_source` and asserts exactly one QueryLog statement beginning `SELECT count(*), count(`.
- **P2-3:** added `different_filters_reuse_one_source_profile`. On each route, one engine serves `id < 800` then `id < 400`; row counts/fractions are checked and exactly one source profile is required after both requests.
- **P3-1:** removed `_request` and its unused import from `stats::load`, plus the argument at both `service.rs` call sites.
- **P3-2:** added one line under the plan's Parked list about first-request full-source profiling on huge NULL-heavy database tables.

## Mutation evidence

Each mutation changed only the source-profile block in `stats.rs`, temporarily, with a saved copy of the final production file. Neither remains.

1. Replaced `source_stats(conn, table, &resolved.columns)` with a profile of `"cache_0123456789abcdef".main.data`, the raw fixture table. Ran:
   `cargo test -p quark-core --locked --test source_null_fractions view_that_redefines_a_column_under_its_name_still_measures_it -- --exact`
   **RED, exit 101:** the guard reached the source-profile route, then failed its expected price fraction 0.1 assertion. This proves the updated View guard is no longer vacuous. Restored the saved file before the second mutation.
2. Replaced `engine.stats().insert(source_key, stats.clone())` with `let _ = source_key`. Ran:
   `cargo test -p quark-core --locked --test source_null_fractions different_filters_reuse_one_source_profile -- --exact`
   **RED, exit 101:** the second filter observed **2** source profiles, expected **1**. Restored the saved production file before final checks.

## Validation

All Cargo invocations put rustup first on PATH and exported `CARGO_INCREMENTAL=0`.

- Initial focused compilation exposed a test-only attempt to serialize `QueryRequest`, which implements Deserialize only. Replaced it with the existing JSON-deserialization pattern.
- Focused integration binaries before mutations: **PASS**, 10 deferred-fraction tests, 2 sort-stats tests, 3 source-fraction tests.

Final checks after restoring both mutations:

```sh
cargo test -p quark-core --locked --test source_null_fractions --test sort_stats --test deferred_fractions
docs/loop/gate.sh quick features::pages::service::tests sorted_page_reports_source_fractions_and_measures_only_nullable_columns view_that_redefines_a_column_under_its_name_still_measures_it cached_dataset_sort_reuses_prewarmed_stats cached_sql_sort_reuses_prewarmed_stats deferred_fractions different_filters_reuse_one_source_profile undeduped_sorted_page_defers_fractions_then_follow_up_matches_inline
git diff --check
```

All **PASS**, exit 0. Final focused binaries: **15 passed** (10 deferred, 2 sort, 3 source). Quick gate: **GATE PASSED**; fmt, workspace/all-targets clippy with warnings denied, 11 architecture tests, 20 page-service unit tests and every supplied/new filter passed. The final focused rerun also includes the test-comment clarification that sorted pages may defer (L106).

## Scope and limits

Existing dirty work was preserved. No commits, branches, dependencies, agents, Linear calls, live operations, release builds or perf builds. Only the requested files and tests plus this report were edited. Disk remained at 16 GiB free, above the 8 GiB floor. Mutation scratch files were deleted. Full-suite and performance measurements are outside this fix brief; independent re-review remains the parent's gate.
