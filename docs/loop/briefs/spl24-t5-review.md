# SPL-24 T5, two-phase workbook measure: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Context: `docs/perf/spl24-plan.md` (R6, R7, T5), ledger rows L104, L105 and L110, and the reports `docs/loop/reports/spl24-t5-tests.md` and `spl24-t5-code.md`.

**Check:**
1. **Types unchanged.** For every column, is the chosen type exactly what the one-phase code chose, and what Python's `_xlsx_table` chooses (`backend/app.py` about 470–505)? Try the edges: a numeric ratio of exactly 0.9 and just under it; empty and all-NULL columns; declared-date columns, mixed with text or numbers; integer text with a fraction; dates stored as numbers. Write a scratch differential: the old and new `measure` over a randomly generated sheet set, comparing types and values.
2. **Batches.** Does every column land in exactly one batch per phase, in order, with nothing dropped at a batch boundary (15, 16, 17, 31, 32, 33 columns)? Is a phase skipped cleanly when it has no columns?
3. **SPL-23 hardening.** Are the import's limits (width cap, cell-text budget, `memory_limit`, the pre-scan) and its error paths untouched?
4. **Tests** aren't vacuous: in a scratch worktree, set the batch back to 64, or run phase 2 for every column, and check that a route test goes red. Then remove the worktree.

**Gate:** the quick gate line and the whole-binary command in the tests report. No perf build.

**Report** `docs/loop/reports/spl24-t5-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
