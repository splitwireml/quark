# SPL-21 sort ties, step 1: failing tests

Read `docs/loop/briefs/_rules.md` first. The issue, in brief:
- `crates/quark-core/src/relation/builder.rs` (`build_with_rowid`) adds a tie-break (the row position, from `dedupe::position` or the rowid cache in `dedupe::cached`) only when dedupe is on.
- On a View sorted by a column with ties, `ORDER BY price DESC LIMIT 100 OFFSET 500000` over 2M rows with 1,000 distinct prices returned 5 different results in 5 runs.
- So pages can repeat or skip rows, Find can land on a different row than the page shows, and an export's order can differ from the page.

Ruling (Linear `Routing` comment): plain sorts get the same cheap tie-break that dedupe uses. **CTO rule: its cost must not grow with View width.**

**Task:** write tests that fail on the current code:
1. **Determinism.** A sorted View with heavy ties gives identical rows for the same page across repeated runs, and its pages, laid end to end, form a permutation of the rows: no repeats, no gaps.
   - Use a fixture large enough, and with enough threads, that the current code reliably differs. Prove the failure rate (for example, fails in N of N runs).
   - Keep the runtime reasonable, a few seconds at most. If it needs a large fixture, gate it the way the existing perf or heavy tests are gated, and say so.
2. **Agreement.** For the same sorted View, the page rows, Find's selected row and the export's row order all agree.
3. **Width.** A check, or a `perf_acceptance` case, showing the tie-broken sorted page doesn't get slower in proportion to width. Model it on how SPL-13 measured dedupe's width independence: 8 columns against 52, 2M rows; see `docs/plans/2026-10-13-rust-desktop-parity-perf.md` and `crates/quark-core/tests/perf_acceptance/`. This one may pass today; it guards the fix.

Do not fix the code. Rust tests in quark-core. Don't add shared pytest cases that the Python backend would fail.

**Report** `docs/loop/reports/spl21-tests.md`: test names with file:line, the failure output and failure rate, how the width check runs, and the **gate list**.
