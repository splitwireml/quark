# SPL-24 T4 review: XLSX zip level 3

**Verdict: ship.** No P1 or P2. Two P3s, neither needing a change.

Scope: the uncommitted diff outside `docs/loop`: `exports/xlsx.rs` (one line), `exports/xlsx/tests.rs` (the new CI test), `perf_acceptance/main.rs` and the new `perf_acceptance/xlsx_level.rs`.

## Checks

1. **Every export path gets the level.** `write_xlsx` builds the only production `Workbook` (`xlsx.rs:92`) and calls the only production `save_to_writer` (`xlsx.rs:107`), with `set_zip_compression_level(3)` just before it (`xlsx.rs:105`). Multi-sheet exports add every sheet to that one workbook and save it once, so they're covered. Every other `Workbook::new` or `.save(` is a test fixture (`workbooks/tests.rs`, `cache/workbook*/tests*.rs`, `joins/tests.rs`, `engine/tests/lockdown.rs`, `perf_acceptance/routes.rs`). Those fixtures are inputs, not exports.
2. **The CI size check is deterministic.** The test never compares against an absolute byte count. It re-deflates the exported XML with the same `zip` 9.9.0 and `flate2` 1.1.10 that rust_xlsxwriter links, in the same build and on the same CPU, then compares the export to that reference. `cargo tree -e features -i flate2` gives the same feature set on `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu` and `x86_64-pc-windows-msvc`: `zlib-rs` + `miniz_oxide`, with `zlib-rs` selected, all pure Rust and no system libz. So no OS gets a different backend. zlib-rs's `runtime_detection` picks SIMD paths per CPU. That doesn't change how the test behaves, because the export and the reference run through the same detected path. The margins are wide. Levels 3 and 6 are 11 % apart, and the test asserts that gap is over 5 % before it relies on it. Chunked streaming moves the output under 0.1 %, and the tolerance is 2 %. Nothing to harden.
3. **The test isn't vacuous.** I made a scratch worktree at HEAD with the diff applied and the `set_zip_compression_level(3)` line deleted, sharing the target dir. Result: **red**, `sheet1.xml is 544103 bytes deflated; level 3 gives 605544, level 6 543726` (`tests.rs:272`). That's the right reason: the export lands on the level-6 reference. I then removed the worktree with `git worktree remove --force` and `git worktree prune`. `git worktree list` no longer shows it.
4. **No debug leftovers.** The new tests have no `println!`, `dbg!` or `eprintln!`. The code worker's temporary size print in the perf helper is gone (`git diff` on `perf_acceptance/main.rs` shows only the comment and `mod xlsx_level;`).

## Gate

`docs/loop/gate.sh quick sheets_are_deflated_at_zip_level_3 features::exports::xlsx::tests features::exports::tests`: **GATE PASSED**. That covers fmt, clippy and the architecture checks. A direct run of `cargo test -p quark-core --lib features::exports` gave 49 passed, 0 failed, including `sheets_are_deflated_at_zip_level_3`. I made no perf build.

## Findings

- **P3-1. The test's comment is backed by a level-6 measurement only.** The comment says chunking moves the output "under 0.1 %". The tests report measured that at level 6 (544,103 vs 543,726). Nobody has recorded the level-3 delta. The green run shows it's within 2 %, which is all the assertion needs. Failure scenario: none today. If a later rust_xlsxwriter changed its chunking, it would still have to cross a 2 % band before the test failed. No change needed.
- **P3-2. The old cap is now redundant.** `routes.rs` keeps `xlsx_export_of_one_million_rows_meets_its_cap` (15 s cap) beside the new 4.2 s case. The tests report says it stays as it is, per its brief. It's harmless, only redundant. No change in T4.

There is no size cap on export responses (`exports/model.rs` caps only sheets, at 100), so the +12 % size limits nothing. Readers aren't affected: the export is still standard deflate.
