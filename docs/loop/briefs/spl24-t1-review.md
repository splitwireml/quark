# SPL-24 T1, rowid-route pages skip NULL-free source columns: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `docs/perf/spl24-plan.md` (R1, T1), ledger rows L104 and L105, and the reports `docs/loop/reports/spl24-t1-tests.md` and `spl24-t1-code.md`.

**Check:**
1. **Correctness.** Undeduped rowid-route pages now take column fractions from the cached source profile, and skip measuring columns whose source fraction is 0.0. Can a column be NULL in the page while its source fraction is 0.0? Think about replacement and formula columns, cell edits (SPL-22 T2's rowid route), filters, joins, and Views over Views. Is the source cache key invalidated when the source changes (a new version, an edit, a refreshed live source)?
2. **Cold cost.** The first request on each engine now runs a source profile as well as the page stats. Measure that first request at 8 and 52 columns on the 2M fixtures, before and after (stash or revert the one `stats.rs` hunk in a scratch worktree, not in this repo). Is the first page slower for a source where most columns have NULLs, which gets no gain? Say whether it matters.
3. **The four changed counter assertions.** Do they still catch a regression where the source profile reruns on every request?
4. **Tests:** they aren't vacuous; the captured-SQL check would fail if the skip broke. The `_request` parameter: should it simply go?

**Gate:**
- `docs/loop/gate.sh quick` with the filters the code report lists;
- `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1`.

**Report** `docs/loop/reports/spl24-t1-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
