# SPL-24 T2, late rowid fetch for filtered, unsorted pages: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including the untracked test files. Context: `docs/perf/spl24-plan.md` (R2, T2), ledger rows L104 to L106, and the reports `docs/loop/reports/spl24-t2-tests.md` and `spl24-t2-code.md`.

**Check:**
1. **Order and rows.** The inner rowid scan has `LIMIT ? OFFSET ?` with no `ORDER BY`, and only the fetched page is sorted by rowid. Is the inner scan guaranteed to return the same rowids, in insertion order, as the plain path's `LIMIT/OFFSET`, under DuckDB 1.5.4's parallel scans and `preserve_insertion_order`? Try to break it: many row groups, a selective filter, and threads above 1.
2. **Consistency across features.** SPL-21 made paging, Find and export agree on one order. For a filtered, unsorted View, do Find (find next, the row index it reports), export, the result-table cache and page-during-export still agree with the new page order? Check each one, with a test probe if needed.
3. **Routes.** Live sources, real `rowid` columns, non-row-wise Views and uncached TABLEs keep the plain path. Cell-edited Views (SPL-22 T2's rowid route), dedupe and sorts are unchanged.
4. **The two updated existing tests** (`deferred_fractions`, `sort_stats`): do they still guard what they guarded, plus the accepted deferral (L106)?
5. **Tests** aren't vacuous: mutate the route back to plain, or drop the rowid ordering, and check that something goes red.

**Gate:**
- `docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path`;
- `cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions`;
- `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance filtered_deep_page_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1`.

**Report** `docs/loop/reports/spl24-t2-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
