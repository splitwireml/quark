# SPL-22 T3 tests (red): `dynamic_or_filter_threshold = 1000`

Worker `spl22-t3-tests`. Brief: `docs/loop/briefs/spl22-t3-tests.md`. Plan: `docs/perf/spl22-plan.md` (case 3a, T3). Ledger: L85, L92.

**Status:** red, as planned. No production logic changed. Nothing committed.

## Red tests

| Test | File | Result now |
|--|--|--|
| `duckdb_config_sets_the_dynamic_or_filter_threshold_to_1000` | `runtime/dirs/tests.rs` | FAILED: left `"50"`, right `"1000"` |
| `nodes_set_the_dynamic_or_filter_threshold_to_1000_after_lockdown` (flat file, workbook, database nodes) | `runtime/engine/tests/thresholds.rs` | FAILED: `"50"` |
| `workspace_sets_the_dynamic_or_filter_threshold_to_1000_after_lockdown` (mount) | `runtime/engine/tests/thresholds.rs` | FAILED: `"50"` |
| `join_engine_sets_the_dynamic_or_filter_threshold_to_1000_after_lockdown` | `runtime/joins/tests.rs` | FAILED: `50` |
| `import_connection_sets_the_dynamic_or_filter_threshold_to_1000_after_lockdown` | `runtime/cache/workbook_import/tests/threshold.rs` | FAILED: `50` |
| `null_fixture_fetch_costs_the_same_at_8_and_52_columns` (width, `QUARK_PERF_WIDTH`) | `tests/perf_acceptance/nulls.rs` | FAILED: 52-column page is 3.09× the 8-column one |

Perf red output (ratio mode):

```
NULL fixture, dedupe on grp: first page, 8 columns                   93.41  recorded
NULL fixture, dedupe on grp: first page, 52 columns (30 VARCHAR)    288.60  recorded
NULL fixture, dedupe on grp: first page, within 1.5x                288.60  <= 140.112813 ms MISSED
```

The NULL fixture's page keeps 51 rows when deduped on `grp`. That is over the default threshold of 50, so the rowid fetch reads every payload column. The 1000 setting should bring this under 1.5×.

## Decisions

1. **"Node", "mount", "join", "import" mapped to code.**
   - Node: `Engine::open_node`, covering flat file, workbook and database kinds (`engine/tests/thresholds.rs`). The workbook kind goes through `mount/workbook.rs::open_node`.
   - Mount: `Engine::open_workspace` (`runtime/mount.rs`).
   - Join: `AppState::open_join` (`runtime/joins.rs`).
   - Import: `import_connection` in `workbook_import.rs`.
2. **Import is only partly covered (gap).** The columnar importer (`runtime/cache/columnar.rs`, `import`) is the one that locks down its file. It is a private method on a private importer, with no seam a test can reach. The test for it would need a `cfg(test)` hook or a `pub(crate)` opener, which is a production change. I did not add one. The workbook import is the only import connection a test can reach. Decision for the code worker or orchestrator: add the seam, or accept the gap.
3. **Import is never locked down in production.** The brief says "after lockdown", so the import test locks its connection itself (`lock_down_paths(&conn, &[])`) before reading the setting. Lockdown does not change the threshold. Only the open-time config sets it.
4. **Perf case measures the first `/sql` page.** The "fetch" is not separable from the page through the public routes, so the case times the whole first page (count, stats and fetch), as the baseline's `page` step does. The 300 ms cap (`PAGE_CAP_MS`) applies only under `QUARK_PERF_WIDTH=all`. Ratio mode enforces only the 1.5× check, as the sibling cases do.
5. **P2-4 guard raised from 6 to 7** (`tests/test_ci_supply_chain.py`, `test_width_ratios_run_only_on_macos_core`). The new case is picked up by the existing regex. The guard's minimum was 6, though. With 7 cases, renaming one file's case still left 6, so `test_width_ratio_guard_rejects_unmatched_cases[cell_edits.rs]` failed. Raising the minimum to 7 restores the guard's purpose. The CI `run:` string is unchanged.
6. **Layout.** Architecture caps test files at 400 lines. `engine/tests/lockdown.rs` (378 before) and `workbook_import/tests.rs` (390 before) would have passed it, so the new tests went into sibling files (`engine/tests/thresholds.rs`, `workbook_import/tests/threshold.rs`) declared from their parents. Test-only visibility changes: five helpers in `engine/tests/lockdown.rs` are `pub(super)` (`setting`, `two_uploads`, `workbook_upload`, `database_upload`, `node_record`). `null_sources` in `spl22_baseline.rs` and `PAGE_CAP_MS` in `dedupe.rs` are `pub(super)`. `main.rs` declares `mod nulls;`.

## Gate state

| Check | Result |
|--|--|
| `cargo fmt --all --check` | pass (after one rustfmt pass on the new `thresholds.rs`) |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test -p quark-core --locked --test architecture` | pass, 11 of 11 |
| `uv run pytest -q` (full Python suite) | 240 passed, 4 skipped |
| `uv run pytest -q tests/test_ci_supply_chain.py -k width` | 3 passed |
| Neighbouring lib tests (`lockdown dirs joins workbook_import`) | all pass except the 5 new red tests |

`docs/loop/gate.sh quick` was not run. It fails by design on red tests.

## Gate list for the code worker

Cargo filters (lib, fast):

```
cargo test -p quark-core --locked --lib -- dynamic_or_filter_threshold_to_1000
```

Perf, as CI runs it (ratio mode, debug, macOS). Set the env var, or the case skips and passes silently:

```
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance null_fixture_fetch_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
```

Full CI width filter (all seven cases):

```
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
```

Guard:

```
uv run pytest -q tests/test_ci_supply_chain.py -k width
```

Note for `gate.sh quick`: its `cargo test --workspace -- <filter>` runs without `QUARK_PERF_WIDTH`. The width cases then skip and pass, so a quick-gate filter of `the_same_at_8_and_52_columns` proves nothing about the ratio. Use the perf command above.
