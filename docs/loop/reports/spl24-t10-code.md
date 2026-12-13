# SPL-24 T10 code: workbook nodes attach their cache read-only

Worker: spl24-t10-code (opus-high). Nothing staged or committed.

## What changed

- **`runtime/mount/workbook.rs` `open_node`:** no copy, no DETACH. Each sheet is `CREATE VIEW main."<sheet>" AS SELECT * FROM "cache_<hash>".main."<sheet>"` over the cache attached `READ_ONLY` through T10a's private link (`attach_alias`, `<spill>/<key>.duckdb`). Each view gets the comment `quark:sheet:"cache_<hash>"`. Then `lock_down_dirs(&conn, &[])`, as before: the list stays empty, since the engine reads only the link it attached before lockdown (sealed, L122).
- **`relation/describe.rs` `datasets`:** a view commented `quark:sheet:` is listed as `TABLE`, so `GET /datasets` and every dataset id stay as they were when the sheets were tables (the golden's `type: TABLE`). New `SHEET_VIEW` const.
- **`relation/target.rs`:** a `TABLE` dataset that is sorted and not deduped used the table itself as `rowid_table`. A view has no rowid, so for a sheet view it now uses the cache's own sheet table (`sheet_table`), whose rowids are the sheet's positions, as the copied table's were. `cache_table` and `sheet_table` share one comment parser, `cache_hash`, which checks the comment names an attached `cache_<16 hex>` database and rebuilds the relation from the hash and the view's own name (nothing from the comment reaches SQL but a validated hash).

Why views in `main` and not `USE <cache>`: the read test pins no tables in `current_database()` and exactly one attached catalog, and `main."Sales"` must keep resolving for user SQL.

## Tests

- Un-ignored `workbook_node_reads_its_sheets_from_the_attached_cache` and `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb`.
- **P2-3 change (L123), the only test edit beyond the un-ignores:** the read test's attached-path assertion now requires a `readonly` catalog whose path's folder canonicalizes to the engine's `temp_directory` (its spill folder), and on Unix has the same `(dev, ino)` as `<cache>/columnar/<key>.duckdb`; elsewhere only the folder is checked. Helper `same_file`, and `setting` imported from `lockdown`. Nothing else in any test changed.
- Mutants, both red then restored: listing sheet views as `VIEW` (golden fails at line 227), and `rowid_table` = the view (golden fails at line 79).

## Stayed green, unchanged

`workbook_node_cannot_write_its_cache_or_reach_another_file` (now non-vacuous: the cache is attached and its alias resolves), every `cannot_write`, `cannot_reopen` and `cache_seal` test, `workspace_cannot_write_an_attached_workbook_cache`, `lockdown::*`, `dirs::tests::lockdown_*`, `workbook_node_answers_match_the_copying_node` (golden byte-equal, not re-recorded), `two_workbook_nodes_on_one_key_read_one_cache`, `deleting_a_workbook_node_while_its_own_engine_holds_the_cache`. **L105 drop clause: not triggered;** no SEC-5 or SEC-6 test was weakened.

## P3-3

No DETACH path is left in `src` outside tests (`grep DETACH` finds only doc comments in `files.rs` and `attach.rs`). The node keeps its link attached for its life; the link goes with the spill folder on drop.

## Perf (this Mac, test profile, run alone; load average 4.7 from other sessions)

- `five_workbook_nodes_grow_the_footprint_well_under_todays_19_mb_each`, 100,000 × 10: **0.8 MB per node**, twice (cap 6 MB; before T10 18.5 and 18.2 MB).
- `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb`, 20,000 × 10: **262,144 B per node** in `duckdb_memory()`, all five (before 6,819,840 B; bound ¼ of that).

## Gate

- `docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes`: **GATE PASSED** (fmt, clippy, architecture, all filters).
- `cargo test -p quark-core --locked`: **703 passed, 0 failed, 33 ignored.**

## Notes for review

- `lockdown::workbook_node_cannot_read_other_uploads`'s doc line about sheets held in memory is now stale (the tests report predicted it); left alone, as the brief forbids test edits.
- The `quark:sheet:` literal appears in `describe.rs`'s SQL beside the `SHEET_VIEW` const; keep them in step.
- A sorted page on a sheet now reads rowids from the attached cache table instead of a memory copy; the cache is immutable, so positions match (golden confirms).
