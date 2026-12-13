# SPL-24 T10 fix: review findings (ledger L131)

Worker: spl24-t10-fix. Nothing staged or committed.

## Changes

- **P3-1.** `relation/describe.rs` `datasets()`: a view is listed as `TABLE` only when it lives in the engine's own database (`current_database()`) and its comment is exactly `quark:sheet:"<name>"` for an attached database `<name>` matching `cache_[0-9a-f]{16}` (`duckdb_databases()`). Anything else stays `VIEW`. `target.rs` needed no code change: a sheet's `TABLE` now always has the attached catalog `sheet_table`'s `cache_hash` join finds, and a user's view with the comment is a `VIEW`, so it takes the `cache_table` route and gets no rowid table, as before T10.
- **Test** `a_users_view_with_a_sheet_comment_stays_a_view` (`crates/quark-core/tests/workbook_node_values.rs`): the review's P7 probe. A user `.duckdb` holds `COMMENT ON VIEW v IS 'quark:sheet:"cache_0123456789abcdef"'`. Attached through `POST /api/nodes/attach`, `v` is listed as `VIEW`, and its page sorted by `n desc` answers `3, 2, 1`. **Mutant:** with the old `starts_with(comment, …)` rule, the test fails (`v` listed as `TABLE`). Restored afterwards.
- **P3-3.** The SQL binds `SHEET_VIEW` as `?`, so the prefix is spelled once. The query is now a raw string.
- **P3-2.** Fixed: `workbook_attach.rs:1-5` (module doc: the cache path joins no allowlist; DuckDB lists the link and its `.wal` names), `workbook_attach.rs:92` (dropped "Green today …"), `lockdown.rs:110`, `docs/security/threat-model.md` SEC-5 patch, `docs/perf/spl24-plan.md:203`.
- **P2-1.** Exit-deviations row #25 rewritten: sheets are views over the read-only cache, listed as `TABLE`; hand-written SQL loses `rowid`, `pragma_storage_info` and the `information_schema` table type; unused by frontend, backend and pytest (L131); alternative named: `USE` of the attached catalog, at the cost of every engine-internal CREATE naming its catalog.

## Gate

- `docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes a_users_view_with_a_sheet_comment_stays_a_view`: **GATE PASSED** (fmt, clippy, architecture, all filters; the golden test byte-equal).
- `cargo test -p quark-core --locked`: 704 passed, 0 failed, 33 ignored.
