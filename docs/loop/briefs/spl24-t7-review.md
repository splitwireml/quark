# SPL-24 T7, delete a workbook cache with its last node: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `docs/perf/spl24-plan.md` (R8, T7), ledger rows L104, L105 and L114, and the reports `docs/loop/reports/spl24-t7-tests.md` and `spl24-t7-code.md`.

**Check:**
1. **Never deletes a cache still in use.** Every source kind that can reference a workbook cache counts in the "still used" check: workbook nodes in any project, sheet subsets, renamed nodes, and versions or Views built on the node. Try to make it delete a file that is still needed.
2. **Races.** A delete racing an import or confirm of the same workbook: can the new node end up with no cache file? Say what the catalog lock covers.
3. **Paths.** The removed path comes only from `workbook_key` inside the cache directory, never from user input.
4. **The test split** (the workbook helpers and the oversized-node test moved to `tests/workbook.rs`): nothing was weakened or lost.
5. **Tests aren't vacuous:** in a scratch worktree, drop the shared-use check and confirm the shared test goes red. Then remove the worktree.

**Gate:** `docs/loop/gate.sh quick runtime::sources::tests`.

**Report** `docs/loop/reports/spl24-t7-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
