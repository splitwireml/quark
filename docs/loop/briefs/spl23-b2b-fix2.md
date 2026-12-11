# SPL-23 batch 2b: fix round 2 (small)

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L54, which is binding.

**Task:**
- Set `CELL_TEXT` in `crates/quark-core/src/runtime/cache/workbook.rs` to `256 << 20` (256 MiB per sheet).
- Update the assertion in `workbook/tests/memory.rs` that pins its value. That changes the spec under L54; it doesn't weaken the test.
- Make sure the 422 error message for an over-budget sheet tells the user what to do. For example: "This sheet has more cell text than Quark can import from a workbook (256 MiB). Save it as CSV and import that instead." Check existing user-facing wording for the right tone.
- In `docs/security/threat-model.md`, update N1, SEC-3 or SEC-18, wherever the budget is stated.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b2b-tests.md`;
- `cargo test -p quark-core --locked` (full).

**Report** `docs/loop/reports/spl23-b2b-fix2.md`.
