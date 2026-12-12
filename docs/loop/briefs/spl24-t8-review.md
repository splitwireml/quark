# SPL-24 T8, limit sheet width to 4,096 columns: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `docs/perf/spl24-plan.md` (R7, T8), ledger rows L105 (Q2), L115 and L116, and the reports `docs/loop/reports/spl24-t8-tests.md` and `spl24-t8-code.md`.

**Check:**
1. **Every staging path** enforces the limit: confirm, preview or inspect, re-import after eviction, and project mounts. Can a sheet wider than 4,096 columns reach staging any other way, for example when its first row is narrow and later rows are wide?
2. **Error mapping.** The new context keeps every existing `is::<WorkbookTooLarge>` check working, and its 422 detail is clear to a user ("4,096 columns"). The frontend shows that detail: find where import errors are rendered.
3. **SPL-23 guards** are untouched: the pre-scan, the cell-text budget, `memory_limit`.
4. **L116:** the HTTP refusal test's bound is 3 s, and its structural no-cache check still holds.
5. **Tests aren't vacuous:** in a scratch worktree, set the limit back to 16,384 and confirm the tests go red. Then remove the worktree.

**Gate:** the quick gate line in the tests report.

**Report** `docs/loop/reports/spl24-t8-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
