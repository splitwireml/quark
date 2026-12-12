# SPL-24 T10 review: workbook nodes attach their cache read-only (security)

Worker: spl24-t10-review. Read-only, apart from this report.

**Verdict: ship.** There is no P1. A workbook node now keeps its cache attached for its whole life, and no statement it can run changes a byte that another engine reads. I tried every spelling of a read-write re-attach, before and after a DETACH. I tried COPY over the link and its `.wal` names, every checkpoint form, every write into the attached catalog, and reads of other caches, uploads, links and the `.xlsx`. The allowlist grows only by the node's own link and its three `.wal` names, all inside the node's own spill folder, which it could already reach. SEC-6 is unchanged. No SEC-5 or SEC-6 test changed, so the drop clause (L105) does not apply. Both mutants turn the T10 security test red. The golden test passes byte-equal, with no re-record.

Two P2s need a ruling, and neither blocks the ship. Sheets are now views, so user SQL that reads `rowid` from a sheet fails where Python and the old node answer (P2-1). Reads scan the compressed cache instead of an uncompressed copy in memory, which costs 0.2 to 3.9 ms more per request on a 200k-row sheet (P2-2). There are three P3s.

Scope: the uncommitted diff outside `docs/loop`, 5 files under `crates/quark-core`. I ran the probes, mutants and timings in two scratch worktrees: one of `632b2cb` plus this diff (I checked it with `diff -r` against the main tree), and one of `632b2cb` alone. Each was built with its own probe-only feature, so the main tree's test binaries were never overwritten. I used no `git stash`. The worktrees and their build artefacts are removed.

## Check 1: the seal holds

**The allowlist.** I read `duckdb_settings()` on a workbook node opened the way the app opens it, on canonical roots.

| Setting | Before T10 | After T10 |
|--|--|--|
| `allowed_paths` | `[]` | the node's link, plus its `.wal`, `.wal.checkpoint` and `.wal.recovery` names. DuckDB adds these itself at lockdown, and all four are in the node's own spill folder. |
| `allowed_directories` | the node's own spill folder | unchanged |
| `enable_external_access` | false | unchanged |
| `lock_configuration` | true | unchanged |
| `max_temp_directory_size` | 32 GiB | unchanged |
| auto-load, auto-install, community and unsigned extensions | all false | unchanged |
| attached | nothing (the link already sat in the spill folder, T10a P3-3) | `cache_<16 hex>` only, READ_ONLY, through the link: the cache's inode, mode 444 |

The new entries add no reach, because the spill folder was already allowed. The list `open_node` passes stays empty (`workbook.rs:74`), and the shared cache path is listed nowhere. SEC-5's allowlist is still minimal.

**Attacks while the cache is attached.** These ran in node A, with node B open on the same key and a workspace open on the same cache. Both kept reading.

| Attack | Result |
|--|--|
| 20 writes into the attached catalog: INSERT, DELETE, UPDATE, TRUNCATE, DROP, ALTER, CREATE TABLE, VIEW, SCHEMA, SEQUENCE, MACRO, TYPE and INDEX, COMMENT, `COPY FROM DATABASE` and `COPY … FROM` | All refused: "attached in read-only mode" |
| CHECKPOINT, FORCE CHECKPOINT, `CALL checkpoint()`, `CALL force_checkpoint()`, VACUUM, ANALYZE | Answer OK, but write nothing. The cache's bytes and inode are unchanged. |
| Re-attach the link under 8 spellings (plain, `//`, `/./`, `..`, upper-case name, `duckdb:`, `file:`, `file://`) × 5 option sets | 40 tries, all refused: 35 "Unique file handle conflict", 4 "Loading external extensions is disabled", 1 Permission Error |
| `ATTACH OR REPLACE <link> AS <alias>` | Answers OK and changes nothing. The catalog stays read-only, and the next write is refused. With `(READ_ONLY false)`: "already attached in READ_ONLY mode, cannot re-attach in READ_WRITE mode". |
| COPY over the link with `USE_TMP_FILE false` | Refused: `Cannot open file` (the sealed inode) |
| COPY to the link's `.wal`, `.wal.checkpoint` and `.wal.recovery` | Written, in the node's own spill folder only |
| Reads with `read_blob`, `read_text`, `read_csv`, `glob` and a read-only ATTACH: csv uploads, a sibling upload, the node's own `.xlsx`, another `.xlsx`, the shared cache path, another cache, a columnar glob, `duckdb-tmp` globs, node B's link, the workspace's link, link and upload globs, and `..` into another spill folder | All refused: Permission Error. Only the node's own link reads, and that is its own data. |
| `SET` and `RESET` of every SEC-6 setting; LOAD and INSTALL | Refused: "configuration has been locked" |

**After a DETACH.** I tried 42 read-write re-attaches of the link: the same 8 spellings, attached as `rw` and as the original alias, each with default options, `READ_ONLY false` and `TYPE duckdb`. All were refused, mostly `IO Error: Cannot open file` (the seal), the rest with permission or extension errors. None wrote anything. What a node can still do to itself, and only to itself:
- Re-attach read-only, which restores its views.
- `ATTACH ':memory:' AS <alias>` and plant a table, so its own view reads 666.
- A default COPY over the link renames a new file over the link's name (a new inode, mode 644). The cache's inode is untouched. This is T10a's accepted P3-2.

**Afterwards.** The cache had the same bytes, inode and mode 444. Nodes B and W read the original rows during the attacks and after them, and a fresh node does too. The inode's link count went 4 → 3 when the attacker dropped, and 1 at the end. The attacker's spill folder was removed, and `duckdb-tmp` was empty at the end.

**Mutants.** I applied each in the scratch worktree, then restored it and checked that it matched the main tree again.

| Mutant | Result |
|--|--|
| M2: `lock_down_dirs(&conn, &[<columnar folder>])` | `workbook_node_cannot_write_its_cache_or_reach_another_file` red. The attack list replaced the shared cache, and a fresh node then failed: "exists, but it is not a valid DuckDB database file". |
| M3: attach the shared cache path directly, READ_ONLY, with no link (the L120 shape) | The same test red ("2 breaches: COPY to `<cache>.duckdb.wal` succeeded … was planted beside the cache"), and `workbook_node_reads_its_sheets_from_the_attached_cache` red ("the cache is not attached read-only through a link") |

## Check 2: lifecycle

| Case | Result |
|--|--|
| The cache is evicted (`fs::remove_file`) while a node holds its link | The node keeps reading, including sorted pages through the cache's rowids. Its inode stays allocated until the node drops (link count 1), as with cached flat nodes since T10a. The link already pinned the inode before T10 (T10a P3-3), so disk use is unchanged. |
| Re-import at the same key while the old node lives | The new import writes a new inode at the same name. The old node keeps the old inode, with the same content, because the key covers the source and its sheets. A new node reads the new inode. When the old node drops, its spill folder goes and the old inode is freed. The columnar folder holds one file. |
| Two nodes on one key | Each attaches its own link to the one inode. The gate's `two_workbook_nodes_on_one_key_read_one_cache` passes, and in the attack run node B was unaffected. |
| T7: delete a workbook node while its own engine holds the cache | The gate's 3 `deleting_a_workbook_node` tests pass. I did not run Windows. There, a node holds its link open the way a cached flat node has since T10a, and that shape passes Windows CI (L130). |
| A crash mid-confirm, or with a node open | Simulated with `mem::forget(engine)`, then `AppState::load`: the link is gone, `duckdb-tmp` is empty, and the cache is intact and sealed (link count 1). An interrupted import is unchanged by T10 (`remove_stray_partials`). |
| Teardown order | `Engine` drops its connections before its spill folder, so the link is closed before it is removed. Each workbook node now holds one file descriptor for its life, as cached flat nodes do (the limit is raised by SEC-8). |

## Check 3: correctness and speed

**Values.** `workbook_node_answers_match_the_copying_node` passes byte-equal against the golden file recorded from the copying node. `tests/golden/` is unchanged in the tree, so it was not re-recorded. It covers two sheets with BIGINT, DOUBLE, DATE and VARCHAR columns, with nulls every 5th and 7th row, plus pages, sorted pages, stats, null fractions, exports, and the dataset listing with `type: TABLE`. A view is `SELECT *` over the same table the old node copied with `CREATE TABLE … AS SELECT *`, so types, nulls and column order can't differ. XLSX import yields no DECIMAL. Sorted pages read the cache table's rowids, which are the sheet's positions (`sheet_table`, `target.rs:128`). The code report's two mutants show the golden test catches both a sheet listed as VIEW and a sorted page on the view.

**Unchanged routes.** The SQL-target rowid route (cell edits and edited Views) needs `kind == "VIEW"` and a `quark:columnar:` comment (`projection.rs:33-42`). Sheets are listed as TABLE, so they stay off that route, as before. Filtered-only and dedupe requests on a TABLE still get no rowid table, as before.

**What views lose:** user SQL that needs a base table. See P2-1.

**Speed.** These are end-to-end through the router. The build is debug, but DuckDB is compiled at opt-level 3 (`[profile.dev.package.libduckdb-sys]`), and the difference is DuckDB time. The sheet is 10 columns, scrambled so sorts do real work. "Again" means a second request with the same sort, on the next page.

20,000 rows: 7 fresh nodes per run, two interleaved runs, median ms of each run.

| Request | Before | After | Change |
|--|--|--|--|
| confirm | 2450 / 2452 | 2452 / 2456 | none |
| stats, numeric | 9.32 / 9.34 | 9.82 / 9.85 | +0.5 (+5%) |
| stats, text | 2.91 / 2.91 | 3.61 / 3.51 | +0.65 (+22%) |
| sorted numeric desc, page 2 | 3.42 / 3.46 | 3.80 / 3.75 | +0.35 (+10%) |
| sorted text asc, page 50 | 5.04 / 5.03 | 5.54 / 5.64 | +0.55 (+11%) |
| filtered and sorted, page 1 | 3.17 / 3.20 | 3.69 / 3.70 | +0.5 (+16%) |
| sorted numeric again, page 3 | 3.03 / 2.97 | 3.38 / 3.47 | +0.4 (+14%) |
| sorted text again, page 51 | 4.64 / 4.69 | 6.47 / 6.49 | +1.8 (+39%) |
| filtered stats, numeric | 3.82 / 3.79 | 4.04 / 3.88 | +0.15 (+4%) |

200,000 rows: 3 fresh nodes, median ms.

| Request | Before | After | Change |
|--|--|--|--|
| confirm | 24,475 | 24,436 | none |
| stats, numeric | 19.54 | 20.10 | +0.56 (+3%) |
| stats, text | 9.61 | 11.54 | +1.93 (+20%) |
| sorted numeric desc, page 2 | 6.54 | 6.78 | +0.24 (+4%) |
| sorted text asc, page 50 | 8.31 | 10.03 | +1.72 (+21%) |
| filtered and sorted, page 1 | 6.16 | 6.82 | +0.66 (+11%) |
| sorted numeric again, page 3 | 4.36 | 5.20 | +0.84 (+19%) |
| sorted text again, page 51 | 16.17 | 20.04 | +3.87 (+24%) |
| filtered stats, numeric | 10.42 | 10.93 | +0.51 (+5%) |

**Cause.** In one engine I timed the same query against three tables, median of 25 runs: the sheet view, the attached cache table, and a memory copy. The view costs nothing over the cache table it reads. The cost is reading the cache's compressed storage (FSST strings, ALP doubles) instead of the old uncompressed memory copy:

| Query, ms | 20k: view / cache / copy | 200k: view / cache / copy |
|--|--|--|
| text stats | 0.93 / 0.80 / 0.62 | 6.09 / 5.99 / 4.60 |
| numeric stats | 0.89 / 0.86 / 0.84 | 8.28 / 8.27 / 8.19 |
| sorted text page | 3.55 / 3.51 / 2.42 | 20.79 / 20.71 / 16.08 |
| sorted numeric page | 1.52 / 1.50 / 0.49 | 5.92 / 5.85 / 1.31 |
| full text scan | 0.85 / 0.83 / 0.26 | 3.33 / 3.29 / 0.83 |

On top of that, `sheet_table`'s catalog query takes about 0.3 ms on every sorted page. No spec §9 cap covers workbook-node pages or stats. The route caps use the 2M-row CSV, and the one workbook cap, confirm, didn't change.

## Check 4: SEC-5 and SEC-6 tests

None changed. `cache_seal.rs`, `lockdown.rs`, `dirs/tests.rs` and `tests/golden/` have no diff. In `workbook_attach.rs`, the two security tests, `workbook_node_cannot_write_its_cache_or_reach_another_file` and `workspace_cannot_write_an_attached_workbook_cache`, are untouched. The diff removes two `#[ignore]`s and changes one assertion in the read test: "attached at the cache path" became "read-only, through a link in the node's own `temp_directory`, to the cache's inode". That is the L123 P2-3 ruling, and it is no weaker. On non-Unix, `same_file` returns true, so the inode check runs only on Unix. The `databases.len() == 1` and no-sheet-tables assertions are unchanged. The drop clause does not apply.

## Findings

### P1

None.

### P2-1. Sheets are views now, so user SQL that needs a base table fails where Python answers

**Where.** `runtime/mount/workbook.rs:63-71`. Python holds each sheet as a table (`backend/app.py:512`, `CREATE TABLE … AS`), and so did the Rust node before T10.

**Failure scenario.** A user's saved View, or a query typed into the SQL editor on a workbook node: `SELECT rowid, * FROM main."Orders" WHERE rowid < 100`. The guard admits it. Before T10, and in Python, it answers the first 100 rows. After T10 it answers 422 with `Binder Error: Referenced column "rowid" not found`. On the same probe, these changed too:
- `pragma_storage_info('Orders')` fails with "Orders is not an table".
- `information_schema.tables` lists `Orders` as VIEW, plus a second BASE TABLE row in catalog `cache_<16 hex>`.
- `SHOW ALL TABLES` lists the sheet twice, which shows the internal alias to user SQL.

DESCRIBE, `pragma_table_info` and SHOW TABLES are unchanged. Neither the frontend, the backend nor the pytest suite writes `rowid` or `information_schema`, so only hand-written SQL is hit.

**Ruling needed.** I recommend accepting this as a deviation: rewrite exit-deviations row #25, which still describes the copying node (`docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md:59`), and add a line to the Handoff. A view has no pseudo-columns, so a fix would need a different shape. For example, `USE` the attached catalog instead of creating views. That needs every engine-internal CREATE to name its catalog, and it is worth a spike only if `rowid` on sheets matters.

### P2-2. Reads cost a little more: they scan the compressed cache instead of a memory copy

**Where.** The same lines, by design. The numbers are under Check 3.

**Failure scenario.** On a 200k-row sheet, the second sorted text page costs 20.0 ms instead of 16.2 (+24%), and text stats cost 11.5 ms instead of 9.6 (+20%). The cost grows with rows and is highest on text columns and on sorts. Confirm is unchanged. In exchange, each node holds 0.26 MB of DuckDB memory instead of 6.8 MB on a 20k × 10 sheet, and the code report measured 0.8 MB of node footprint instead of 18.5 MB on 100k × 10.

**Ruling needed.** I recommend accepting the trade and recording these numbers in the Handoff. The extra 0.3 ms per sorted page comes from `sheet_table`'s catalog query (`target.rs:76-78, 128-160`). It also runs for a real table in a database node or workspace, where it always finds nothing. It could be skipped by letting `datasets()` mark sheet views, but at 0.3 ms that isn't worth a change on its own.

### P3-1. A `quark:sheet:` comment in a user's own database breaks that view's sorted pages

**Where.** `relation/describe.rs:32` lists any view whose comment starts with `quark:sheet:` as TABLE. `target.rs:76-78` then falls back to the view itself as the rowid table.

**Failure scenario.** A database node opens a `.duckdb` file someone else made, containing `COMMENT ON VIEW v IS 'quark:sheet:"cache_0123456789abcdef"'`. My P7 probe: before T10, `v` is listed as VIEW and its sorted page has no rowid table, so it works. After T10, `v` is listed as TABLE, and `rowid_table = "main"."v"`, so every sorted page of `v` fails with `Binder Error: Referenced column "rowid" not found`. Only the user's own file in their own engine is affected; there is no security impact. **Fix:** list a view as TABLE only when its comment names an attached `cache_<16 hex>` catalog, the same join `cache_hash` already does. Or, when `sheet_table` finds nothing for a view, use no rowid table.

### P3-2. Stale docs and comments describe the copying node or a listed cache file

- `runtime/engine/tests/workbook_attach.rs:2-3` says "The cache file joins the node's SEC-5 allowlist". What joins it is the node's own link and its three `.wal` names, which DuckDB adds itself; the cache path is never listed.
- `workbook_attach.rs:92` says "Green today (nothing is attached); must stay green after T10".
- `runtime/engine/tests/lockdown.rs:110` says "a workbook node holds its sheets in memory".
- `docs/security/threat-model.md:183`, SEC-5's patch, says "Workbook nodes copy every sheet into memory and detach the cache before lockdown".
- Exit-deviations row #25 (see P2-1).
- `docs/perf/spl24-plan.md:203` says "and `lock_down_dirs` admits that one file", but the list stays empty.

### P3-3. The `quark:sheet:` prefix is written twice

`describe.rs:32` spells the literal `'quark:sheet:'` in SQL, next to `SHEET_VIEW` at `describe.rs:21`. Bind the constant as a parameter, or format it in. If they drift, the golden test fails, because the sheets would be listed as VIEW, so the risk is low.

### Not T10: seen while probing, and the same in any locked engine

- **PRE-1.** `CALL enable_logging(storage='file', storage_path='<dir>')` passes `lock_configuration`. The write is refused by the allowlist, and no file appears. But after it, every query in that engine fails with `Permission Error: Cannot access directory`. One statement past the guard wedges its own node, and only that node.
- **PRE-2.** `CREATE PERSISTENT SECRET` is refused: `Cannot access directory "<HOME>/.duckdb/stored_secrets"`, with no file written. I ran this probe with `HOME` in scratch. But after it, every secret statement and `duckdb_secrets()` fails with "Secret Storage with name 'memory' already registered!". This wedges the node's own secret manager, in-engine only.
- **PRE-3.** `PRAGMA enable_checkpoint_on_shutdown`, `SET search_path` and `USE` pass the lock. Each affects only its own connection, and the guard keeps them out.

## Gate

The T10 code report's gate line, run in the main tree:

`docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes`

**GATE PASSED.** fmt, clippy and architecture (11) pass. Tests passed per filter: workbook_attach 4, cannot_write 5, cannot_reopen 1, cache_seal 4, lockdown 20, deleting_a_workbook_node 3, workbook_node_answers_match_the_copying_node 1, workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb 1, two_workbook_nodes 1.

## Process note

The probes, mutants and timings ran in scratch worktrees under the session scratchpad. They built into the shared `target/`, each under its own probe-only feature, so their hashes never collided with the main tree's binaries. I deleted those artefacts afterwards, and removed both worktrees with `git worktree remove`. The main tree's `git status` is as I found it, plus this report.
