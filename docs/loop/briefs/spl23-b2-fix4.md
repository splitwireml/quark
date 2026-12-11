# SPL-23 batch 2: fix round 4 (small)

Read `docs/loop/briefs/_rules.md` first, including its new disk rule, then ledger row L43 and item 1 of `docs/loop/reports/spl23-b2-fix3.md`.

**Task:** give `xl/workbook.xml` its own whole-part limit of 16 MiB, matched by normalized basename the same way as the existing `.rels` limit (L41 N2). Reuse that mechanism; add no new state machine.

**Test:** a `workbook.xml` over a small injected limit is rejected, and a normal workbook passes. It must fail before your change.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`;
- `cargo test -p quark-core --locked` (full).

The target folder was just deleted, so the first build is cold.

**Report** `docs/loop/reports/spl23-b2-fix4.md`.
