# SPL-22 T2, cell-edit numbering as source position: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `docs/perf/spl22-plan.md` (Case 1, option 1A, and T2), ledger rows L83, L85 and L88, and the reports `docs/loop/reports/spl22-t2-tests.md` and `spl22-t2-code.md`.

Check, with correctness first. A View rewritten to `rowid + 1` must give exactly the rows and values of the original SQL.
1. **Is the equivalence sound?** Does `row_number() OVER ()` equal `rowid + 1` for every chain the classifier accepts? Try to break it:
   - a filter, sort, LIMIT, DISTINCT, GROUP BY, join, UNION, sample or QUALIFY anywhere below the numbering, including nested in a subquery or hidden in a `*` level;
   - a non-cached or live-file source, which has no `rowid`;
   - a cache that's partly written or rebuilt;
   - parallel scans on a large cache;
   - a user column literally named `rowid`;
   - `row_number()` with a FILTER clause or a named window.
2. **`*` propagation:** a `*` level must not add `rowid` again. Check for duplicate or ambiguous columns, and for a `*` that drops or reorders a column the page needs.
3. **Python parity:** Rust's results must equal Python's for the shared pytest cases. Read the test that covers an edited row winning its group.
4. **The perf harness changes (L88):** the interleaved median of 7, the switch and the pinned CI string. Are they sound and not flaky? Do the tests really exercise the new route rather than passing vacuously?

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the width cases with `QUARK_PERF_WIDTH=ratio`;
- the 2M parity case;
- the shared dedupe pytest on both backends.

**Report** `docs/loop/reports/spl22-t2-review.md`: ranked findings, each with a concrete failing input, and a verdict: `ship` or `fix`.
