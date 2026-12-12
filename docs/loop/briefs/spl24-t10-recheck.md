# SPL-24 T10: recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Read:
- `docs/loop/reports/spl24-t10-review.md` (the findings);
- ledger row L131 (the rulings);
- `docs/loop/reports/spl24-t10-fix.md`.

**Check:**
- Is each of P3-1, P3-2, P3-3 and the P2-1 doc fixed as L131 rules?
- **P3-1:** can a user `.duckdb` view still be mistaken for a sheet? For example, a view whose comment names a catalog that happens to be attached, such as `memory`, `system`, `temp`, or a workspace's other aliases. Does the `duckdb_databases()` check add cost per page?
- In a scratch worktree, rerun the P3-1 mutant and confirm its test goes red. Then remove the worktree.
- Did the fix add anything new that's wrong?

**Gate:** the fix report's gate line.

**Report** `docs/loop/reports/spl24-t10-recheck.md`, with a verdict: `ship` or `fix`.
