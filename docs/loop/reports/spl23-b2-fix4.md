# SPL-23 batch 2, fix round 4

Worker: `spl23-b2-fix4`. Ledger L43.

**Result:** `xl/workbook.xml` now has its own whole-part limit of 16 MiB (`WORKBOOK` in `check.rs`). It is matched by normalized basename, the same way as the `.rels` limit (L41 N2). No new state.

- Change: `check.rs` adds `const WORKBOOK: u64 = 16 << 20` and `remaining = remaining.min(WORKBOOK)` when `name == "workbook.xml"`.
- Test: `oversized_workbook_xml_is_rejected` in `tests/versions.rs`. It passes with 1 MiB of padding and rejects 17 MiB, in both `check_workbook` and `sheet_names`.
  - I put it in `versions.rs` because `budget.rs` would have gone over the 400-line test cap.
  - Red before the fix: with the limit disabled, the test failed. The fix was restored afterwards.
- Gate: `docs/loop/gate.sh quick workbook_check oversized_workbook` passed. `cargo test -p quark-core --locked` passed (490 unit tests and all integration tests).
- The limit is a plain const, not an injected one, so the test uses the real `BUDGET` with 17 MiB of padding. No `Budget` field was added.
