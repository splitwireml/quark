# SPL-24 T10: P2-A, a cheaper sheet-marker check

Read `docs/loop/briefs/_rules.md` first, then ledger row L132 (binding) and `docs/loop/reports/spl24-t10-recheck.md` (P2-A, with its timing table and probe).

**Task:** replace the correlated `EXISTS (… duckdb_databases() …)` in `relation/describe.rs` with the recheck's **Rust-side** check: get the attached `cache_<16 hex>` catalog names (one cheap query, or from what the engine already knows), and decide in Rust whether a `quark:sheet:` view counts as a TABLE. Keep `target.rs` consistent with it. Behavior must match the current code exactly:
- `current_database()` only;
- the comment is exactly `quark:sheet:"<d>"`;
- `<d>` is attached and full-matches `cache_[0-9a-f]{16}`.

**Verify:**
- the P3-1 test stays green, and its mutant (trusting any marker) turns it red;
- the golden values test stays byte-equal;
- re-run the recheck's timing probe, if it's in its scratch or report, or a equivalent median-of-201. Report old, EXISTS, and yours, for the workbook-node and database-like shapes.

**Gate:**
- the T10 fix report's gate line;
- `cargo test -p quark-core --locked`.

**Stage nothing and commit nothing.**

**Report:** one line with `hc send`, including the timings.
