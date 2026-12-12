# SPL-24 T2: filtered, unsorted pages fetch cached rows late

Worker `spl24-t2-code`, 2026-12-12. Brief `docs/loop/briefs/spl24-t2-code.md`; plan R2/T2; binding L104, L105, L106.

**Result: PASS.** All required non-perf-profile gates pass. The existing T2 route and row-order tests are unchanged. No commits, Python changes, release/perf builds, Linear operations or agents.

## Changes

- `relation/target.rs`: filtered page requests can resolve an eligible cache or row-wise cached projection to `rowid_table`. Real `rowid` columns, live files and non-row-wise SQL retain the plain path. An uncached dataset TABLE also retains the plain path for filtered, unsorted requests; its existing sorted route is preserved.
- `relation/builder.rs`: filtered, unsorted, undeduped requests with a rowid source use the existing `dedupe::cached` path. Unfiltered, unsorted requests still use the plain path.
- `relation/builder/dedupe.rs`: when the only order is the physical position and there is no dedupe, limit the narrow rowid scan in insertion order before fetching payloads. Sort only the fetched page by the hidden physical position. Sorted/deduped queries keep their inner ordering. `LIMIT ? OFFSET ?` remains bound in one page query, as the QueryLog route test verifies.
- Necessary caller changes, approved by `t1ct`: both `features/pages/service.rs` resolution calls pass filter presence; `relation/filtered.rs` and `features/pages/service/tests/results.rs` pass `false` for the new flag. The three flags remain explicit because dedupe/sort also determine whether an uncached TABLE qualifies; they do more than decide whether rowids are needed.
- `relation/target/tests.rs`: adds a guard for an uncached filtered TABLE, including preservation of its sorted route.
- `tests/deferred_fractions.rs`: replaces the obsolete `undeduped_filtered_page_stays_inline` expectation with `undeduped_filtered_page_defers_fractions_then_follow_up_matches_inline`. It asserts pending nullable fractions, exact total, exact follow-up values of 0.25, equality to an inline 100k-row target, and reuse of completed fractions by the next page. `t1ct` explicitly approved this accepted behavior update.
- `tests/sort_stats.rs`: filtered prewarming now asserts exactly two count queries (one source profile plus one filtered measurement), unchanged across both subsequent sorted requests. The unfiltered expectation stays exactly one. All row, total and fraction assertions remain.

## Accepted source-profile and deferral effect

Filtered, unsorted, undeduped pages now get T1's source profile when they use an eligible cache-backed dataset or row-wise SQL projection. If the source has **more than 100,000 rows**, **more than 100 rows match**, and its projected columns contain NULLs, those nullable fractions are pending on the page and completed exactly by the follow-up. NULL-free columns remain 0.0 immediately. Targets at or below 100k rows or results at or below 100 matches stay inline. Live sources, real-rowid sources and unsupported Views retain the plain path. `backend/app.py` is unchanged.

## Debug timings, before and after

Same Mac, debug Rust with DuckDB's existing opt-level 3, fresh filters, median of five runs; width runs interleave 8 and 52 columns. Before and after used the same two ignored tests. The after run followed the full suite and width gate, with no concurrent build/test job started by this worker.

| Case, milliseconds | Before | After |
|--|--:|--:|
| Dataset filtered page at offset 1M, 8 columns | 29.77 | 4.64 |
| Dataset filtered page at offset 1M, 52 columns | 393.72 | 6.82 |
| SQL filtered page at offset 1M, 8 columns | 29.94 | 4.90 |
| SQL filtered page at offset 1M, 52 columns | 393.09 | 7.44 |
| Reshape deep page at offset 1M, qty > 10 | 55.77 | 5.82 |

Width ratios fell from 13.23x to 1.47x on dataset and from 13.13x to 1.52x on SQL. The separate all-width ratio gate measured T2 at 4.45 / 6.86 ms on dataset and 4.68 / 7.16 ms on SQL, both below 4x.

Timing command, executed before and after:

```sh
cargo test -p quark-core --locked --test perf_acceptance -- --ignored --nocapture --test-threads=1 filtered_pages_at_52_columns_meet_the_30_ms_cap reshape_deep_page_meets_the_20_ms_target
```

Before: exit 101, both tests miss their timing targets. After: exit 0, both pass even in debug. These are debug measurements, not reference perf-profile acceptance. The perf-profile commands and the ignored full reshape table were not run, as the code brief excludes the perf-profile gate list.

## Gates

All commands used rustup first on PATH and `CARGO_INCREMENTAL=0`. Disk remained about 16 GiB free; no scratch files were left.

```sh
docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest -q tests/test_ci_supply_chain.py -k width
cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions
cargo test -p quark-core --locked
```

- Quick gate: **PASS**, including fmt, workspace/all-targets clippy with warnings denied, 11 architecture tests and every supplied filter. The plain-path filter also exercises the new uncached-TABLE unit guard.
- All-width ratio gate: **PASS**, 10 passed, including the existing SPL-21, SPL-22 and T1 cases; 133.33 seconds.
- Python width guards: **PASS**, 3 passed, 58 deselected.
- Four focused binaries: **PASS**, 18 tests (3 late fetch, 3 source profile, 2 sort stats, 10 deferred fractions).
- Full core suite: **PASS**, 650 passed, 24 ignored, no failures. Unit binary: 557 passed, 1 ignored; all integration binaries and doc tests green.
- `git diff --check`: **PASS**.

The initial red route was reproduced (two guards green, route test red). Intermediate focused failures exposed the two stale test assumptions described above; both were updated for the approved source-profile/deferral behavior. All final gates pass. Existing tester-owned T2 route/order and performance tests, and unrelated dirty files, were preserved.
