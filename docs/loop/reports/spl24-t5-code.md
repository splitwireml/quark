# SPL-24 T5 code: two-phase workbook measurement

Worker `spl24-t5-code`, 2026-12-12. Brief `docs/loop/briefs/spl24-t5-code.md`; plan R6/R7/T5; binding L104, L105 and L110. **PASS** for the implementation and requested gates. Independent review remains with the parent.

## Change

Only `crates/quark-core/src/runtime/cache/workbook_import.rs` changed in production.

- `MEASURE_BATCH_COLUMNS = 16` names the bound and explains the quadratic binding cost from R7.
- Phase 1 measures filled count, numeric ratio and `has_fraction` for every column in batches of at most 16.
- Phase 2 measures DATE and TIMESTAMP ratios and `has_time` only when the numeric threshold is not met and the declaration is `Other`, again at most 16 columns per query. It reuses the phase-1 filled count, preserving NULL ratios for empty columns, and writes results back by original column index.
- DATE, TIMESTAMP and TIME declarations skip phase 2: their serial conversions never consult those ratios. The tester explicitly permits skipping the latter two declarations too.
- `column_expression` and Python are unchanged. The 0.9 threshold and Python's declaration/numeric/timestamp/date/text precedence remain intact.

No tests were edited or weakened. The tester's existing dirty/untracked files and the parent's worker log were preserved. CodeGraph was attempted first but reported no usable index; ordinary source inspection followed without indexing.

## Gates

All Cargo commands used rustup first on PATH and `CARGO_INCREMENTAL=0`.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
docs/loop/gate.sh quick workbook_import::tests::two_phase sparse_sheet_of_4096_columns_confirms typed_measures_keep_column_order_across_batches typed_tables_follow_python_rules serial_dates_reinterpret_only_when_declared
cargo test -p quark-core --locked --test wide_sheet_confirm
cargo test -p quark-core --locked
```

- Quick gate: **PASS**, including fmt, workspace/all-target Clippy, 11 architecture checks, all four two-phase tests and every other requested filter. The new route tests now pass without changes.
- Whole `wide_sheet_confirm` binary: **PASS**, 1 test, 1.81 s in debug.
- Whole core suite: **PASS**, 662 passed and 29 ignored across library, binaries and integration tests; no failures. Library alone: 562 passed, 1 ignored. Its wide-sheet integration case took 1.85 s.
- `git diff --check`: **PASS**.

## Performance, this Mac

One perf build, separated from timing:

```sh
cargo test -p quark-core --profile perf --test perf_acceptance workbook_measure --no-run
CARGO_INCREMENTAL=0 cargo test -p quark-core --profile perf --test perf_acceptance workbook_measure -- --ignored --nocapture --test-threads=1
```

Build: 3m 49s. The subsequent prescribed command reused it (0.43 s Cargo preparation). The load check after building showed background applications, with no compiler work or Spotlight among the busiest processes. No other test/build job ran alongside timing. Both timing tests passed; each reported figure is the harness median of three fresh workbook confirmations.

| Case | Before, tester report | After | Cap | Decrease |
|--|--:|--:|--:|--:|
| Confirm, 100,000 x 10 | 1815.7 ms | 1511.4 ms | 1600 ms | 16.8% |
| Sparse sheet, 4,096 columns | 3754.9 ms | 1640.2 ms | 2500 ms | 56.3% |

The before figures come from `spl24-t5-tests.md`, rather than a second pre-change build in this worker.

Cheap RSS probe, using the already-built executable:

```sh
/usr/bin/time -l target/perf/deps/perf_acceptance-b5f55a128e0395da workbook_measure::sparse_sheet_of_4096_columns_confirms_within_its_cap --exact --ignored --nocapture --test-threads=1
```

**PASS**; median 1524.5 ms, maximum RSS **1,667,039,232 bytes (1589.8 MiB / 1.55 GiB)**, peak memory footprint 1,241,139,192 bytes. This is the entire wide-only test process across its three confirmations on one app state, not a single-confirm fresh-server peak. It is not directly comparable to R7's single-confirm memory figures.

Disk free was 16 GiB before building, 14 GiB at the lowest sampled check, and 16 GiB after cleanup. `target/perf` (1.6 GiB) and the two harness fixture directories `target/tmp/spl24-t5-{confirm,wide}` were deleted; their absence was checked.

Final production file SHA-256: `5dc58ba28b2a5f74896dcba703bdba18fa57f1f5a8aaea040ee88b20a519ab0b`.

No full cross-platform CI dispatch, frontend/browser checks or live application run was performed by this worker. No commits, pushes, Linear access or additional agents.
