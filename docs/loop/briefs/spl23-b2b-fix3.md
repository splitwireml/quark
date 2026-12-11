# SPL-23 batch 2b: fix round 3

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `docs/loop/reports/spl23-b2b-recheck1.md` (findings N1, N2 and P2-2) and ledger row L55, which is binding.

Fix the following, each with a test that fails before your fix:
- **N1:** thread one remaining-budget counter through `build` and `stage_sheet`, so `CELL_TEXT` is per import.
  - Test: two sheets each under a small injected budget, together over it, are rejected.
  - Reword the 422 to name the sheet that crossed the budget, keeping the advice to save as CSV.
  - Measure the reviewer's 8-sheet repro: debug `quark-dev-server`, `/usr/bin/time -l`, and a 2.5 GiB footprint watchdog. Report RSS and footprint.
- **N2:** a duplicate `r` on `<c>` must not get past the row preflight. Test it.
- **P2-2:** bring SEC-18 in `docs/security/threat-model.md` up to date, per the recheck.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b2b-tests.md`;
- `cargo test -p quark-core --locked` (full).

Clean up your scratch when you're done.

**Report** `docs/loop/reports/spl23-b2b-fix3.md`.
