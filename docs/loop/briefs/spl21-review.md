# SPL-21 sort ties, step 4: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report. You may read anything in the repo.

**Scope:** the uncommitted diff (`git diff`). Plain sorts get a stable tie-break:
- dataset routes reuse dedupe's rowid late-fetch route (`dedupe::cached`);
- cached SQL Views resolve their cache rowids;
- uncached SQL falls back to the `row_number()` position.

It also changes stats-cache and result-cache identity handling, a shared pytest assertion (ledger L23) and a perf harness.

Context:
- the ledger rows L22 to L26 (`docs/loop/ledger.md`);
- the reports `docs/loop/reports/spl21-tests.md` and `spl21-code.md`;
- the spec sections on caches in `docs/plans/2026-10-08-rust-desktop-parity-design.md`.

Look for, in order:
1. **Correctness.**
   - Any route where page, Find and export can still disagree.
   - Rowids that aren't stable: deleted rows, cache rebuilds, a source re-registered between page and export, joins, workbook sources, filters.
   - Collisions with a user column named like the hidden position or `rowid`.
2. **Cache identity.**
   - Stats or result caches serving a stale or wrong entry after this change.
   - Keys that now differ between producer and consumer.
3. **Dedupe** behaviour unchanged.
4. **Perf.** The L24 1.5× bound and the 2,000 ms cap are really measured, not dodged by the harness. And: any route whose cost now grows with width.
5. **Tests weakened** by the changed helpers or assertions.

Run the quick gate from `docs/loop/briefs/spl21-code.md`, plus `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl21-review.md`: ranked findings (P0, P1 or P2, each with an ID, file:line, a concrete failure scenario and a fix), the gate results, and a verdict: `ship` or `fix`.
