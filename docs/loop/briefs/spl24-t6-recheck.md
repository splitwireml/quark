# SPL-24 T6: recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Read `docs/loop/reports/spl24-t6-review.md` (the findings), ledger row L112 (the rulings) and `docs/loop/reports/spl24-t6-fix.md`.

**Check:**
- Is each of P2-1 and P3-1 to P3-4 fixed as L112 rules?
- Rerun mutant M3 yourself, in a scratch worktree, and confirm the new crate test and the parity test both go red. Then remove the worktree.
- Did the fix add anything new that's wrong, including to byte identity?

**Gate:** the fix report's gate list (rebuild the dev server first).

**Report** `docs/loop/reports/spl24-t6-recheck.md`, with a verdict: `ship` or `fix`.
