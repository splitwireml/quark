# SPL-24 T4, XLSX zip level 3: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Context: `docs/perf/spl24-plan.md` (R5, T4), ledger row L105 (Q4), and the reports `docs/loop/reports/spl24-t4-tests.md` and `spl24-t4-code.md`.

**Check:**
1. The level applies to every XLSX export path, including multi-sheet exports and any other place that saves a `Workbook`. grep for `save_to_writer`, `save(` and `Workbook::new`.
2. The CI size check is deterministic across OSes and zlib backends (Linux and Windows CI too, not only this Mac). If it could flake, say how to make it robust.
3. The size check isn't vacuous: revert the setting in a scratch worktree and check it goes red. Then remove the worktree.
4. Nothing debug-only, such as a leftover `println!`, is in the tests.

**Gate:** `docs/loop/gate.sh quick sheets_are_deflated_at_zip_level_3 features::exports::xlsx::tests features::exports::tests`. No perf build.

**Report** `docs/loop/reports/spl24-t4-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
