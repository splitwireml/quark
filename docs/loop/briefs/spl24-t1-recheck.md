# SPL-24 T1: recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Read `docs/loop/reports/spl24-t1-review.md` (the findings), ledger row L106 (the rulings) and `docs/loop/reports/spl24-t1-fix.md`.

**Check:**
- Is each of P2-1, P2-2, P2-3 and P3-1 fixed as L106 rules?
- Rerun the two mutations yourself, in a scratch worktree, and confirm each new test goes red. Then remove the worktree.
- Did the fix add anything new that's wrong?

**Gate:** the fix report's gate list.

**Report** `docs/loop/reports/spl24-t1-recheck.md`, with a verdict: `ship` or `fix`.
