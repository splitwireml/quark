# SPL-24 T10: review fixes

Read `docs/loop/briefs/_rules.md` first, then ledger row L131 (binding) and `docs/loop/reports/spl24-t10-review.md`.

**Task:** make exactly these fixes. **Stage nothing and commit nothing.**
1. **P3-1:** `describe.rs` lists a `quark:sheet:` view as TABLE, and `target.rs` uses it as a sheet, only when the catalog named in its comment is attached in this engine (check `duckdb_databases()`). Add the review's P7 probe as a test: a database node over a user `.duckdb` holding `COMMENT ON VIEW v IS 'quark:sheet:"cache_0123456789abcdef"'` lists `v` as VIEW, and its sorted page works.
2. **P3-3:** spell the prefix once. Bind `SHEET_VIEW` or format it in.
3. **P3-2:** fix every stale comment and doc the review lists, including the `threat-model.md` SEC-5 patch and `spl24-plan.md:203`.
4. **P2-1:** rewrite row #25 in `docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md` to describe the T10 node: sheets as views over the read-only cache, with `rowid`, `pragma_storage_info` and the `information_schema` type lost in hand-written SQL. Name the alternative, `USE` of the catalog.

**Gate:**
- the T10 code report's gate line, plus your new test;
- `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t10-fix.md`.
