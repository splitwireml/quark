# SPL-23 batch 2b, import memory: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger rows L39, L41 and L47 (binding), then:
- N1 in `docs/loop/reports/spl23-b2-recheck1.md`;
- P1-c in `docs/loop/reports/spl23-b2-recheck2.md`;
- P2-d in `docs/loop/reports/spl23-b2-recheck4.md`;
- the wide-row section of `docs/loop/reports/spl23-b2-review.md`.

**Task:** write failing tests and minimal stubs; change no production logic.
1. **Width:** a sheet with `A1` plus `XFE1` (16,385 columns) is rejected with `WorkbookTooLarge` when imported. `XFD1` is accepted, or at least isn't rejected for width. A reference like `ZZZZZZZ1`, which overflows `u32`, is rejected without panicking in debug.
2. **N1:** an injectable cell-text budget. A sheet whose cells reference one shared string repeatedly, so the total exceeds a small injected budget, is rejected on import. A normal sheet passes.
3. **The DuckDB import connection** has a `memory_limit` set. Assert it by querying `current_setting('memory_limit')` on the connection the import uses, through a test seam.
4. **P2-d:** a route test showing that an OLE-signature upload answers 422.

Keep everything fast: generate fixtures in the test, inject small budgets, and use no multi-MiB files.

**Gate list:** the cargo test filters.

**Report** `docs/loop/reports/spl23-b2b-tests.md`: the failure output, the stubs and the gate list.
