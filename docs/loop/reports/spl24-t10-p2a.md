# SPL-24 T10 P2-A: Rust-side sheet-marker check (ledger L132)

Worker: spl24-t10-p2a. Nothing staged or committed.

## Change

`relation/describe.rs` `datasets()` only. `target.rs` is unchanged. Its `cache_hash` already joins the exact
`quark:sheet:"<d>"` comment to an attached `<d>` in `current_database()`, and it checks 16 hex, so a sheet
listed as `TABLE` still always resolves.

- The single listing query returns a 4th column. For a view in `current_database()` whose comment
  `starts_with(SHEET_VIEW)`, the column holds the comment. For every other row it is `NULL`.
- Only if some row carries such a comment does a second query run:
  `SELECT database_name FROM duckdb_databases() WHERE regexp_full_match(database_name, 'cache_[0-9a-f]{16}')`.
- In Rust, a row becomes `TABLE` only when its comment is exactly `SHEET_VIEW + '"' + d + '"'`, with `d` in
  that list. This is the same rule as the `EXISTS` version: `current_database()` only, the exact comment,
  and `d` attached and full-matching the pattern.
- Both statements use `prepare_cached`. Most of the cost was planning (the recheck found the same).
  `describe()` stays on `prepare`, because its SQL varies.

## Verify

- `a_users_view_with_a_sheet_comment_stays_a_view` passes. **Mutant** (trust any marker: `if comment.is_some()`):
  it goes red, with `v` listed as `"type":"TABLE"`. Restored afterwards.
- Golden `workbook_node_answers_match_the_copying_node` passes (byte-equal).
- Probe: `crates/quark-core/tests/zz_p2a_probe.rs`, now deleted. A copy is in the session scratchpad.
  It asserts that the three variants list the same rows, then times each as the median of 201 runs
  after 20 warm-ups. Build: dev, with duckdb at opt-level 3. old and EXISTS are mapped through `dataset_id`,
  like `datasets()`. A second probe test checks that the cached statement follows catalog changes:
  a new view appears, and after a cache is DETACHed its sheet is listed as `VIEW`, equal to EXISTS.

Times in ms:

| Shape | old (`starts_with`) | EXISTS | new, `prepare` | new, `prepare_cached` (shipped) |
|--|--|--|--|--|
| Workbook node, 1 cache × 5 sheets | 0.30 | 0.98 | 0.46 | **0.34** |
| Workbook node, 1 cache × 50 sheets | 0.40 | 0.98 | 0.58 | **0.46** |
| Database-like, 200 views, no caches | 0.65 | 1.22 | 0.74 | **0.67** |
| Workspace-like, 20 caches × 5 sheets + 100 views | 0.71 | 1.31 | 0.96 | **0.83** |

The old and EXISTS figures come from the same run as the shipped column. The `prepare` column is from an
earlier run, which had old at 0.28 to 0.71 and EXISTS at 0.82 to 1.34.

## Gate

- `docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes a_users_view_with_a_sheet_comment_stays_a_view`: **GATE PASSED**.
- `cargo test -p quark-core --locked`: all pass, 704 tests, 0 failed.

## For the recheck

- `prepare_cached` keeps up to 16 statements per connection (duckdb-rs default). Nothing else in the crate uses it.
  A cached statement over `duckdb_*()` table functions holds no catalog entries: DETACH worked in the probe,
  and `deleting_a_workbook_node` passes.
- P3-A (the `current_database()` clause is not pinned by a test) is still open and was not in this brief.
