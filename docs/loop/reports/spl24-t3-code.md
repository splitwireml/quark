# SPL-24 T3 code: one quantile list per numeric column

Worker `spl24-t3-code`, 2026-12-12. Brief `docs/loop/briefs/spl24-t3-code.md`; plan R3/T3; binding L104, L105 and L108. **PASS** for the requested code and gates; independent review remains with the parent.

## Change

- `crates/quark-core/src/relation/profile/numeric.rs`: one `quantile_cont(field, [0.25, 0.5, 0.75])` with the existing finite-value filter. Read its JSON list at indices 0, 1 and 2 into the existing `p25`, `median` and `p75` keys. An all-NULL aggregate remains three JSON nulls. Counts, other statistics, histogram bins and the cached `"stats"` response shape stay the same.
- `crates/quark-core/src/features/charts/box_plot.rs`: aggregate one quartile list per label, then extract its SQL list entries at indices 1, 2 and 3 in `summary`. The existing whisker, fence, outlier, count and label logic consumes the same scalar columns.

No test changes, dependency changes or Python changes. Existing tester-owned files and parent-owned loop files were preserved. No commits, pushes, Linear calls or agents started. CodeGraph was tried first; its CLI reported that no usable index exists, so ordinary file tools were used.

## Verification

All cargo commands used rustup first on PATH and `CARGO_INCREMENTAL=0`.

- `docs/loop/gate.sh quick quantile relation::profile::numeric features::stats features::charts::box_plot features::charts::histogram`: **PASS** (exit 0). Includes fmt, workspace/all-target clippy with warnings denied, 11 architecture tests, 5 quantile value/SQL-route tests, 6 numeric profile tests, 3 stats tests, 4 box tests and 14 histogram tests. The histogram's cached-profile reuse test passed.
- The unchanged quantile guards compare INTEGER, DECIMAL and DOUBLE values against three separate calls, including NaN/infinity exclusions, all-NULL, one-row and grouped cases. Both logged-query checks now see one list aggregate.
- `cargo test --profile perf -p quark-core --test perf_acceptance -- --ignored --nocapture --test-threads=1 one_quantile_list`: **PASS**, both timing tests. Build 3m 52s; tests 3.29s. No other verification build or suite ran concurrently with the perf command.
- `cargo test -p quark-core --locked`: **PASS** (exit 0), 656 passed, 0 failed, 26 ignored across 23 test summaries, including doc tests. The two T3 ignored caps were exercised separately above.
- `git diff --check`: **PASS**.

## Performance

Reference Mac, perf profile. Each after figure is the harness median of five requests from one invocation; before figures are the tester's recorded red run in `spl24-t3-tests.md`, not a new baseline run by this worker.

| Case | Before (ms) | After (ms) | Reduction | Cap (ms) | Result |
|--|--:|--:|--:|--:|--|
| Stats, one quantile list | 99.8 | 63.5 | 36.4% | 90 | PASS |
| Box chart, one quantile list | 61.9 | 46.1 | 25.5% | 50 | PASS |

Disk: 16.09 GiB free before the perf build; lowest observed 14.55 GiB, above the required 8 GiB; 16.01 GiB after cleanup and the full core suite. `target/perf` was deleted and its absence checked. No session scratch files remain.

Not run: the full frontend/Python/live gate or unrelated ignored performance cases; the brief requests the quick gate, two T3 perf caps and the full core suite. Timing evidence is local to this Mac and this run.
