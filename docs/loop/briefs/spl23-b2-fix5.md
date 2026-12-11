# SPL-23 batch 2: fix round 5 (small)

Read `docs/loop/briefs/_rules.md` first, then ledger row L44 and the P1-d and P2-c findings in `docs/loop/reports/spl23-b2-recheck3.md`.

**P1-d:** in `check`, reject before any zip or calamine work any file whose first 8 bytes are `D0 CF 11 E0 A1 B1 1A E1`. Use `WorkbookTooLarge` or a sibling error that maps to 422, with a clear message: password-protected or legacy (.xls) workbooks aren't supported.
- **Test:** the reviewer's 2.2 KB polyglot shape is rejected **without** calamine being called. Make sure the test can't hang: assert on the check alone.

**P2-c:** raise the differential test to 1,536 cases. Report its runtime in debug.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`;
- `cargo test -p quark-core --locked` (full).

**Report** `docs/loop/reports/spl23-b2-fix5.md`.
