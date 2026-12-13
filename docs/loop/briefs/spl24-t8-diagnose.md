# SPL-24 T8: why a 4,097-column refusal costs as much as a confirm on CI

Read `docs/loop/briefs/_rules.md` first, then ledger rows L116, L127, L129 and L133 (binding). Use the `diagnosing-bugs` skill's loop: reproduce, minimise, hypothesise, instrument, fix.

**Facts:**
- `crates/quark-core/tests/wide_sheet_confirm.rs::sparse_sheet_of_4097_columns_is_refused_before_staging` times only the confirm request (`router(state).oneshot`).
- On CI debug builds the refusal took:
  - 4.7 s on macOS and 5.1 s on Ubuntu (run 48979910953);
  - 10.8 s on Windows, against a 9.6 s 4,096-column confirm (run 48986443652; the log is `docs/loop/reports/ci-48986443652-windows-core.log`).
- On this Mac the refusal is far under half a confirm (the T8-timing worker's gate passed).
- The test is a one-row sparse sheet; T8's 422 comes from the `sheet_width` cap in `runtime/cache/workbook.rs`.

**Question:** what does a confirm do before the width check that costs seconds on CI but not here? Candidates to rule in or out with evidence:
- DuckDB extension autoload, install or network attempts;
- a debug-build xlsx parse;
- T5's two-phase measure running before the cap;
- staging or copying the upload;
- engine creation;
- tempdir and antivirus cost on Windows.

Instrument it locally: per-phase timings, a debug build like CI's, and the network blocked if you can. Read the CI log for clues.

**Fix:** if the refusal really does work before the cap, move the cap ahead of that work. That's a production fix, so add a phase-order test that doesn't depend on wall-clock time, for example a counter or hook proving nothing is staged or measured before the refusal. If the shared cost is legitimate and outside the refusal path (say, engine startup), make the test measure only the refusal's own work. Never just loosen the bound.
- Also fix the test file's warning on Windows ("generated 1 warning"), probably an unused import under `cfg`.

**Don't touch:** `relation/describe.rs`, `relation/target.rs`, `mount/workbook.rs` or the T10 test files. T10 is being committed separately.

**Gate:**
- `docs/loop/gate.sh quick sparse_sheet_of wide_sheet workbook_import`;
- `cargo test -p quark-core --locked`.

**Stage nothing and commit nothing.**

**Report** `docs/loop/reports/spl24-t8-diagnose.md`: the evidence, the cause and the fix.
