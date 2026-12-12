# SPL-24 T3, one quantile list per numeric column: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Context: `docs/perf/spl24-plan.md` (R3, T3), ledger rows L104, L105 and L108, and the reports `docs/loop/reports/spl24-t3-tests.md` and `spl24-t3-code.md`.

**Check:**
1. **Same values and same JSON.** `stats[8][0..2]` when the list is NULL (all-NULL column, or every value non-finite under the `{finite}` filter): the JSON must be `null`, as before, not a panic or a missing key. Compare integer, decimal and double columns; DECIMAL quantiles may change type inside a list. The `"stats"` cache and the histogram reading it see the same shape.
2. **The box chart's whiskers and outliers** still use the same p25 and p75.
3. **The tests aren't vacuous:** revert one of the two files in a scratch worktree and check a route test goes red. Then remove the worktree.
4. Anything else the diff gets wrong.

**Gate:** `docs/loop/gate.sh quick quantile`, plus the stats and chart filters from the code report. No perf build.

**Report** `docs/loop/reports/spl24-t3-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
