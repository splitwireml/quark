# SPL-22 T2: fix the aliased star (recheck P1-1)

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `docs/loop/reports/spl22-t2-recheck.md` and ledger row L91, which is binding.

**Task:**
1. **Red tests first,** each run through the engine. Each must stay generic and match the numbering path:
   - the P1-1 scenario: `* AS rowid`, `*rowid` and `* AS "RowID"`;
   - a STAR with EXCLUDE, REPLACE or RENAME, a `COLUMNS(...)` star, and a qualified `s.*`, unless the review's equivalence argument already proves one of these safe. If so, say so in the report.
2. **Then fix:** `plain_star` requires an empty alias and no modifiers.

Weaken no test.

**Gate:**
- `docs/loop/gate.sh quick`, with the filters from `docs/loop/reports/spl22-t2-fix.md` plus the new ones;
- the late-row 2M guard.

**Report** `docs/loop/reports/spl22-t2-fix2.md`.
