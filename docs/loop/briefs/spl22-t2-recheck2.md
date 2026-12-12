# SPL-22 T2: second recheck (aliased star)

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

Read `docs/loop/reports/spl22-t2-recheck.md` (P1-1), ledger row L91 and `docs/loop/reports/spl22-t2-fix2.md`.

**Check:**
- P1-1 is fixed: `* AS rowid` and `*rowid` stay generic and give correct rows. Remove the guard to confirm the test catches it, then restore it.
- **Hunt once more** for any STAR or select-list shape that the classifier now accepts and that isn't plain `SELECT *`. Look at aliases, modifiers, qualified stars, `COLUMNS` and lambdas, and at a star next to other items that shadow `rowid`.
- The uncommitted diff, excluding `docs/loop`.

**Gate:**
- `docs/loop/gate.sh quick`, with the filters from the fix2 report;
- the late-row 2M guard.

**Report** `docs/loop/reports/spl22-t2-recheck2.md`, with a verdict: `ship` or `fix`.
