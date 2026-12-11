# SPL-23 batch 4: recheck round 1

Worker: spl23-b4-recheck1. I checked the fixes against `spl23-b4-review.md`, ledger L60 and `spl23-b4-fix1.md`.

**Verdict: `ship`.** All three findings are fixed. There is one new finding, a P2 test gap that doesn't block. There are no P0 or P1 findings.

## Original findings

| ID | Status | Evidence |
|----|--------|----------|
| P2-1 | **fixed** | `threat-model.md` SEC-6 now has a "Residual" paragraph. It names the PRAGMAs and the client-only SETs, says they are upstream, and says `check_select` refuses them. That is the fix the review asked for. The optional guard test wasn't added, which is fine. |
| P2-2 | **fixed** | `Engine.spill` is now `Option<Arc<EngineSpill>>`. `Engine::hold_spill` gives `ResultCache` a clone, and `start_build` hands that clone to each build thread. The thread drops its connection clone first, then the guard. All four openers call `hold_spill`: node (both arms plus workbook), workspace, and join. Reproduced below. |
| P2-3 | **fixed** | `import_connection` runs `SET max_temp_directory_size = '32GiB'`. It now also opens with `duckdb_config()`, so the extension flags are set too. It is still never locked, as L59 allows. |

### P2-2 reproduction

I built a scratch binary outside the repo against the public API, then deleted it and its artifacts. It opens a real node with `Engine::open_node`. A separate unlocked connection has `memory_limit=48MB` and `temp_directory` set to that engine's own spill folder. The binary starts a result build through `engine.results().note_request` and `start_build`, running `ORDER BY random()` over 30M rows, and waits until the folder holds spill files.

- **Scenario 1: reopen while the newest build spills.**
  - The build had 4 spill files when the binary dropped the engine.
  - The drop took 19.6 ms, and the folder was gone afterwards.
  - The build doesn't complete here. `ResultCache::drop`, which predates this batch, supersedes and joins the newest build before `spill` drops. So a build on a dropped engine is always interrupted and never finishes Ready. That is the existing design; the brief's "the build must complete" can't happen on this path.
  - The thread exited and the folder went in that order, so there was no IO error.
- **Scenario 2: a superseded build that isn't joined is still spilling when the engine drops.** This is the real residue of the original P2-2.
  - Build A spills. Build B starts, which supersedes A, and then the binary drops the engine.
  - The folder **still existed right after the drop**, because A's thread holds the guard. It was removed 7.5 ms later, once A's thread ended.
  - Before the fix, the engine drop would have removed the folder under A.
- **Leftovers.** No spill folders were left in `duckdb-tmp/` afterwards.

### Are the fix-1 tests vacuous?

- **`spill_folder_outlives_its_engine_while_a_holder_remains`: not vacuous, but narrow.** Before the fix it wouldn't compile, because `EngineSpill` isn't `Clone`. Now it checks the "last holder removes the folder" behaviour of `Arc` in `Engine.spill`. It doesn't check that a result build gets a holder (see N1).
- **`the_import_connection_caps_spilling_at_32_gib`: not vacuous.** Without the `SET`, DuckDB reports "90% of available disk space" as a byte value, not `32.0 GiB`, so the assert would fail.

## New findings

### N1 (P2). Nothing tests that a result build actually holds the spill guard

The wiring that fixes P2-2 has no test of its own:
- `Engine::hold_spill` → `ResultCache::hold_spill`;
- `start_build` → `self.spill.clone()`;
- the build thread's `drop(spill)`.

- **Failure scenario.** A later edit could pass `None` in `result_build::start`, or drop the `ResultCache::hold_spill` call. Every gate test would still pass, and P2-2 would quietly come back. Scenario 2 above would then remove the folder under a superseded build that is still spilling.
- **Fix (optional).** Add a test in the results tests: open a node, `note_request` twice, `start_build` with SQL that blocks or runs long, and drop the engine. Assert the folder exists while the build thread lives and is gone once it ends. Alternatively, assert `Arc::strong_count(engine.spill) == 3` while a build runs.

## Fix-1 diff: anything new?

- **No `Arc` cycle.**
  - `EngineSpill` holds only a `PathBuf`.
  - The holders are `Engine.spill`, `ResultCache.spill` (inside the same `Engine`) and build threads.
  - Every build thread ends. Each one is superseded, evicted or joined by `ResultCache::drop`, and its watcher interrupts it within `WATCH_INTERVAL`.
  - So no folder can stay alive for good, and Scenario 2 confirms the folder goes.
- **Two holders inside one engine.** `Engine.spill` and `ResultCache.spill` are redundant but harmless. `results` drops, and joins, before `spill`, so the order is right.
- **Panic in `run_build`.** Unwinding drops the captured `clone` and `spill` without the explicit order. The worst case is DuckDB recreating an empty folder that the next launch's `empty_folder(duckdb-tmp)` removes. Not a finding.
- **Tests that replace a cache.** `*engine.results() = ResultCache::with_capacity(1)` (in `pages/service/tests/results.rs`) builds a cache with no holder. This happens only in tests, so it's harmless.

## Gate

- **`docs/loop/gate.sh quick`** with the b4 gate list (22 names) plus `spill_folder_outlives_its_engine_while_a_holder_remains` and `the_import_connection_caps_spilling_at_32_gib`: **GATE PASSED**.
- **`cargo test -p quark-core --locked`**: exit 0. The lib has 531 passing, and every integration binary is ok with 0 failures.
