# SPL-24 T9 pin tests: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted test diff, excluding `docs/loop`. Per L118, T9 is covered by T1 and T2, and these tests pin that behaviour with no production change. Context: ledger rows L106 and L118, and `docs/loop/reports/spl24-t9-tests.md`.

**Check:**
1. **Not vacuous:** in a scratch worktree, (a) send filtered, unsorted pages back to the plain path (revert T2's `filtered` flag), and (b) make pages skip deferral. At least one T9 test must go red for each. Then remove the worktree.
2. **No duplication:** nothing repeats an existing `deferred_fractions` or `source_null_fractions` case.
3. **The CI ratio case** is picked up by the CI filter, and the guard count is right.

**Gate:** the report's gate list.

**Report** `docs/loop/reports/spl24-t9-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
