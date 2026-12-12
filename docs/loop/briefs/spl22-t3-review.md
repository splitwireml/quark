# SPL-22 T3, threshold 1000: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `docs/perf/spl22-plan.md` (Case 3, option 3a), ledger rows L85, L92 and L93, and the reports `docs/loop/reports/spl22-t3-tests.md` and `spl22-t3-code.md`.

**Check:**
1. **Correctness.** The setting changes only the plan, never results. Does it apply on every connection, including import and columnar, and survive `lock_configuration`? Does the report's "columnar direct-test gap" matter?
2. **Regressions elsewhere.** Joins, pivots, Find, exports or large IN lists could get slower with a threshold of 1000. Measure one join-heavy and one Find case before and after: set it back to the default of 50 in a scratch copy, or through SET in a test connection.
3. **Tests:** they aren't vacuous, and the 1.5× NULL case really exercises the setting.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the width cases with `QUARK_PERF_WIDTH=ratio`.

**Report** `docs/loop/reports/spl22-t3-review.md`: ranked findings, and a verdict: `ship` or `fix`.
