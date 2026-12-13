# SPL-24 T10 P2-A recheck (ledger L132)

Worker: spl24-t10-p2a-recheck. Read-only, apart from this report.

**Verdict: ship.** There is no P0, P1 or P2. The Rust-side check lists exactly what the `EXISTS` version listed, on every P3-1 probe and on the edge cases below. It stays correct after lockdown, DETACH, re-ATTACH and `USE`. The mutant turns the P3-1 test red.

Scope: `relation/describe.rs` in the uncommitted diff, and its callers: `target.rs:61`, `projection.rs:33`, `joins/service.rs:185`, `sources/attach.rs:60`, `sources/uploads.rs:91`, `workbooks/service.rs:51`, and `sources/service.rs:81`. Every caller uses only `id`, `name`, `schema` and `kind`, and the shape of `DatasetInfo` has not changed.

## Equivalence with EXISTS

I wrote a differential probe in a scratch worktree of `632b2cb` plus this diff (`diff -r` against the main tree's `crates/` showed no difference). It asserts `datasets()` == the `EXISTS` SQL (the copy from `spl24-t10-p2a`'s probe) for every case, on schema, name and kind. **All equal.**

| Probe | Result (same for both) |
|--|--|
| Comment names `memory`, `system` or `temp` | `VIEW` |
| The workspace's other aliases: an attached read-only `database_abc` holding a view that names a **live** cache, and a writable `s_database` holding the same kind of view | `VIEW` (not in `current_database()`) |
| Database node: a user file opened as main, with a view naming the cache hash, before and after `enable_external_access=false` + `lock_configuration=true` | `VIEW` |
| User file named `cache_<16 hex>.duckdb` | `[]` in both (PRE-4, as before) |
| View outside `current_database()` | `VIEW` (rows above) |
| Exact `quark:sheet:"<live cache>"` | `TABLE` |
| Near misses: no quotes, a trailing space, a leading space, doubled quotes, an uppercase hex alias, a detached hash, `""`, a bare prefix, a lone `"`, an uppercase prefix, `''`, no comment | `VIEW` |
| After DETACH of the cache | the sheet becomes `VIEW`. After re-ATTACH it is `TABLE` again. |
| After `USE s_database` (the cached statement was prepared before) | both flip the same way (`jv` → `TABLE`, `ok` → `VIEW`). So `current_database()` is evaluated at execution, not frozen into the cached plan. The engine never runs `USE`, so this is only a robustness check. |

By reading the code: the Rust check passes only if the whole comment equals `SHEET_VIEW + '"' + d + '"'`, which is the same as the SQL `=`. `d` must equal, byte for byte, a `duckdb_databases()` name that full-matches the same regex, again the same as the SQL. The `current_database()` and `starts_with` gate is the `EXISTS` clause moved into the projection. A `NULL` comment yields `NULL`, so the row is a `VIEW`. DuckDB catalog names are case-insensitive on ATTACH, but both versions compare the comment case-sensitively against the catalog's stored name, so they agree.

## Is `prepare_cached` safe?

Yes.
- **Lockdown:** the cached statements read only `duckdb_tables()`, `duckdb_views()` and `duckdb_databases()`, and need no external access. In the probe, statements cached before `enable_external_access=false; lock_configuration=true` gave equal results after it. The `lockdown` gate filter (20 tests) passes.
- **Engine reuse / catalog change:** DuckDB rebinds a prepared statement when the catalog changes. A new view, DETACH and re-ATTACH were all seen on the very next call. A cached statement holds no database handle: DETACH succeeded while it was cached, and `deleting_a_workbook_node` passes.
- **Scope:** the cache is per `Connection` (duckdb-rs LRU, 16 entries, and nothing else in the crate uses it). `Connection` is `!Sync`, so it cannot be shared across threads. The cache is dropped with the connection.

## Mutant

In the scratch worktree, I replaced the alias check with `if comment.is_some()`: `a_users_view_with_a_sheet_comment_stays_a_view` goes **red** (`v` is listed as `"type":"TABLE"`), and the golden test stays green. I restored the file (`cmp` matches the main tree), then removed the worktree (`git worktree remove`, then `prune`) and deleted the probe's build artefacts from `target/debug/deps`.

## Anything new wrong?

No.
- **P3-A is still open:** the `current_database()` clause is unpinned by any test (unchanged, and outside this brief).
- **Nit, no action:** a database or CSV engine with no sheet comments never runs the second query, as intended. A workspace runs it only when some main-catalog view has the prefix.
- **Note:** while I worked, `crates/quark-core/tests/wide_sheet_confirm.rs` became modified and `docs/loop/briefs/spl24-t8-diagnose.md` appeared. Neither was made by this worker, and both are outside this scope (another worker, it seems).

## Gate

`docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes a_users_view_with_a_sheet_comment_stays_a_view`: **GATE PASSED**.
