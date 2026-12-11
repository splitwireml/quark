# SPL-21 sort ties, step 5: fix round 1

Read `docs/loop/briefs/_rules.md` first, then the review `docs/loop/reports/spl21-review.md` (findings SPL21-R1 P1 and SPL21-R2 P2, with their Rust reproductions), then ledger rows L22 to L27. L27 is binding for R1.

**R1:** for SQL targets that aren't proven row-wise, drop the `row_number()` fallback. Break ties on every output column after the user's sorts, in the ordered query and in the display SQL. Keep the rowid route for dataset and row-wise SQL. Add the review's grouped repro and a one-to-many join case as tests, for the repeated page, Find agreement and export agreement. Measure the cost at 8 and 52 columns for a grouped View and report it. That's information under L27, not a gate.

**R2:** keep one canonical, unnumbered identity for the statistics cache, independent of whether the page uses physical rowids. Keep the execution SQL and its parameters separate. Add the review's prewarmed cache-view regression (Dataset and Sql, unsorted then sorted page, `count_queries` stays at 1).

No weakening of existing tests.

**Gate:**
- the quick gate from `docs/loop/briefs/spl21-code.md`, plus the new test names;
- `cargo test -p quark-core --locked`;
- `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py`;
- the release width case (L22, L24 and L26 still hold).

**Report** `docs/loop/reports/spl21-fix1.md`: each finding marked fixed or open, the tests added, the measurements, and the gate results.
