# SPL-24 T6 recheck

Worker `spl24-t6-recheck`. Read-only on product code. Scope: the uncommitted diff outside `docs/loop`, plus the untracked tests. Checked against `spl24-t6-review.md`, ledger L112 and `spl24-t6-fix.md`.

**Verdict: `ship`.** All five findings are fixed as L112 rules. M3 is caught by both the crate tests and the parity test. The fix added nothing wrong.

## Findings, one by one
- **P2-1: fixed.** The parity `text` case now has `chr(0) || '=1+1'`, `chr(7) || '-x'` and `chr(65534) || '@x'` (`tests/test_csv_export_parity.py:27`). The new crate test `csv_buffered_formula_prefix_follows_illegal_character_stripping` (`tests/buffered.rs`) checks the same three raw cells against literal expected fields (`'=1+1`, `'-x`, `'@x`), in both single and multi-column modes. The expected values are hard-coded, not taken from the code under test.
- **P3-1: fixed.** `single_empty` now includes `(chr(0))` (`test_csv_export_parity.py:22`).
- **P3-2: fixed.** `csv_buffered_fields_match_existing_lines` now has lone `\r`, `\n`, `"` and `\0=`. The oracle strips illegal XML characters before `csv_text`, as the old `export_cell` path did. Without that, the oracle would wrongly keep the NUL, so the stripping is right, not a weakened test.
- **P3-3: fixed.** `whole_days(delta)` and `DAY_MICROS` in `export/csv.rs` are used by both `write_timedelta` and the quoting arm of `append_csv_field`. Same `num_microseconds().unwrap_or_default().div_euclid(...)` as before, so the output is unchanged.
- **P3-4: fixed.** `csv_line` and its re-export in `export.rs` are under `#[cfg(test)]`, and its doc line calls it the test oracle. The only callers are in `export/tests.rs` and `tests/buffered.rs`. Clippy with `-D warnings` passes, so nothing outside tests still uses it.

## M3 rerun (scratch worktree, now removed)
I made a detached worktree at HEAD in the session scratchpad, applied the diff and the untracked test files, and confirmed by `diff -r` that the only difference from the real tree was M3: the formula check in `write_text_field` replaced with `if text.starts_with(FORMULA_PREFIXES) {`. I shared the main `target/` through `CARGO_TARGET_DIR`.
- `cargo test -p quark-core --locked --lib csv_buffered`: **RED**, 2 failed. The guard test fails on `raw="\0=1+1", single=false` (`"=1+1"` vs `"'=1+1"`). The oracle test fails on `"=\r\n"` vs `"'=\r\n"`.
- Mutant dev server, then `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py`: **RED**, `1 failed, 30 passed`, the failure being `[text]`.
- Removed with `git worktree remove --force`; `git worktree list` no longer shows it.

**Note for later workers:** after building a mutant from a scratch worktree into the shared `target/`, a plain `cargo build` in the main checkout said `Finished` in 0.13s and **did not** replace the mutant binary. The parity run then still showed `1 failed`. I touched `crates/quark-core/src/lib.rs` (mtime only, no change to the content) to force a rebuild, confirmed by `Compiling quark-core`. After that, parity passed 31 of 31. Anyone using a shared target dir for mutants must force the rebuild the same way.

## New problems from the fix
None.
- Byte identity: the fix changes only tests, the `whole_days` extraction (the same arithmetic) and `cfg(test)` gating. The encoding paths the review fuzzed are otherwise untouched.
- `whole_days` and `write_timedelta` agree by construction now, so P3-3's risk is gone.
- `DAY_MICROS` sits only in `export/csv.rs`. The other `86_400_000_000` literals (`export.rs:126`, `scalar.rs:93`, `cell.rs:155-158`) were already there and are out of scope.

## Gate (on the real code, after the forced rebuild)
1. `cargo build -p quark-core --bin quark-dev-server --locked`: **PASS**. `Compiling quark-core` from the main checkout.
2. `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py`: **31 passed**, plus 1 existing deprecation warning.
3. `docs/loop/gate.sh quick csv_ literal`: **GATE PASSED**. Fmt, clippy, 11 architecture tests, 11 CSV tests, 5 literal tests and 1 integration test.
4. `git diff --check`: **PASS**.

Disk: 15 GiB free. The scratch patch and worktree are deleted. No perf or release build was run.
