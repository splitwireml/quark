# SPL-24 T10 tests: workbook nodes attach their cache read-only

Worker: spl24-t10-tests. No production code changed.

## What SEC-5 and SEC-6 guard

User SQL reaches an engine only through `relation/guard.rs`, which accepts one SELECT. SEC-5 and SEC-6 are the second wall, for a statement that gets past that guard.

- **SEC-5 (file reach).** Each engine runs with `enable_external_access = false` and an allowlist. A flat-file node gets its own file plus its columnar cache and the cache's `.wal` (`allowed_paths`). A database node opens its file read-only and gets no list. A workbook node gets an empty list today, because its sheets are copied into memory and the cache is detached (`mount/workbook.rs:60-79`). A workspace gets its sources' files, their caches and the `.wal` files. Spill goes to a per-engine folder that is removed on drop. The point: a node can't read a sibling upload, another node's cache or spill, or any other file.
- **SEC-6 (settings).** `lock_configuration = true` after setup, so no `SET` can widen the allowlist, raise limits, turn external access back on, or autoload, autoinstall or trust extensions. The 32 GiB spill cap is in this lock too.

## How read-only attach interacts with them, and a pre-existing breach

T10 gives a node what a workspace has today: a cache file ATTACHed `READ_ONLY`. I probed that shape on a real workspace engine, at the engine level, with SQL that gets past the guard:

1. `COPY (…) TO '<cache>.duckdb.wal'` **succeeds**. `allowed_paths` admits writes as well as reads, and the `.wal` is on the list.
2. `DETACH <alias>` succeeds, and then `ATTACH '<cache>' AS rw` (read-write) **succeeds**. `INSERT`/`DELETE` into `rw` succeed, and the writes persist in `<cache>.wal`.
3. Proof of tampering: after (2) the workspace engine was dropped and a **fresh workbook node** over the same workbook read `666.0`, the planted row, instead of the real data. The cache is shared by key, so one engine's SQL corrupts what every other node and workspace on that workbook reads.
4. **An empty allowlist does not stop it.** An engine that ATTACHes the cache *before* `lock_down_dirs(&[])` still reads it (good), but after `DETACH` it can re-`ATTACH` the same path read-write. DuckDB keeps a path it attached as allowed. So "attach first, then lock down with no list" is not a fix by itself.
5. Checkpointing failed in these probes only because tempdir paths go through the `/var` → `/private/var` symlink. The tests therefore use canonical roots. On the app's real folders, a checkpoint on DETACH would probably rewrite the `.duckdb` itself.

Severity: **P1 defense-in-depth.** It is not reachable through the UI, since the SELECT-only guard rejects DETACH, ATTACH and COPY. But it is exactly what SEC-5 exists to stop. I did not verify whether flat-file nodes with a columnar cache (`attach_cache` plus `.wal` in `allowed_paths`) have the same hole; by mechanism they very likely do.

**What this means for T10 (L105: drop T10 if SEC-5 is weakened):** if a node copies the workspace's shape, it inherits (1) and (2). `workbook_node_cannot_write_its_cache_or_reach_another_file` will go red, and that is the guard. Whatever T10 does has to survive DETACH followed by a read-write re-ATTACH. These are ideas, not tested:
- make cache files `0444` on disk after import, so a read-write open gets EACCES;
- keep `.wal` off the allowlist;
- refuse DETACH.

**Ruling needed:** the workspace test `workspace_cannot_write_an_attached_workbook_cache` is red today, so it is `#[ignore]`d with a pointer here. Should the workspace fix go in T10, since the same mechanism probably fixes both, or into its own task?

## Tests

| Test | File | Today | After T10 |
|--|--|--|--|
| `workbook_node_reads_its_sheets_from_the_attached_cache` | `src/runtime/engine/tests/workbook_attach.rs` | **red** (1 table in memory) | no tables in `current_database()`; exactly one attached catalog: the cache, `readonly`; `main."Sales"` still reads 2 rows |
| `workbook_node_cannot_write_its_cache_or_reach_another_file` | same | green (vacuous: nothing attached) | must stay green; see the list below |
| `workspace_cannot_write_an_attached_workbook_cache` | same | **red, `#[ignore]`** (pre-existing, 4 breaches) | ruling needed |
| `two_workbook_nodes_on_one_key_read_one_cache` | same | green | two nodes share one RO cache; dropping one leaves the other reading; reopening works |
| `deleting_a_workbook_node_while_its_own_engine_holds_the_cache` | `src/runtime/sources/tests.rs` | green | T7's delete with a default-project node's own engine held: on Unix the file is unlinked, the held engine still reads 3 rows, and a new node on the same workbook re-imports at the same path and reads, including after the old engine drops and after a reopen |
| `workbook_node_answers_match_the_copying_node` | `tests/workbook_node_values.rs` + `tests/golden/workbook_node_values.json` | green (golden recorded today) | datasets (`type: TABLE` included), 6 dataset pages (plain, deep, sorted, filtered, filtered+sorted, deduped), a second sheet, a grouped SQL page, stats on 5 columns plus one filtered, null fractions and the CSV export all byte-equal to today's. Timing fields are stripped. Re-record with `QUARK_RECORD_GOLDEN=1` only by a ruling |
| `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb` | `tests/workbook_node_footprint.rs` | **red** (6,819,840 B per node) | each of 5 nodes of 20k × 10 holds under ¼ of that in `duckdb_memory()`. Loose for CI, because buffer-pool blocks read from the cache still count |
| `five_workbook_nodes_grow_the_footprint_well_under_todays_19_mb_each` | same, `#[ignore]`, macOS | **red**: 18.5 and 18.2 MB per node (baseline, test profile, run alone) | under 6 MB per node; process footprint via `/usr/bin/footprint`, over confirms 2 to 5 |

What the security test refuses with the cache attached: `INSERT`, `DELETE`, `UPDATE`, `DROP`, `ALTER`, `CREATE TABLE/VIEW/SCHEMA` in the attached catalog; `COPY TO` the cache, its `.wal` or the cache folder; `ATTACH` of the cache read-write (two spellings) or of the `.wal`; a new database in the cache folder; `SET allowed_paths`, `SET enable_external_access`, `RESET`, `SET lock_configuration = false`. Reading or attaching the workbook `.xlsx`, sibling CSV uploads, another workbook's upload or another workbook's cache, or a glob over the cache folder. Then `DETACH`, after which there must be no read-write re-attach (three spellings) and no writes through it. At the end: no `.wal`, CSV or `.duckdb` planted beside the cache, and the cache bytes unchanged. Every breach is collected before the test fails, so one run lists them all.

Existing SEC-5 and SEC-6 tests that cover this and must stay green:
- `runtime::engine::tests::lockdown::*`: `workbook_node_cannot_read_other_uploads` (its doc line about sheets held in memory goes stale under T10, but its asserts still hold), `flat_file_node_cannot_read_a_sibling_upload`, `workbook_node_spills_to_its_own_folder`, `every_engine_kind_has_extensions_and_configuration_locked`, and the rest of that module.
- `runtime::dirs::tests::lockdown_*`: `lockdown_allows_only_listed_files`, `lockdown_allows_only_listed_directories`, `lockdown_cannot_be_undone`, `lockdown_locks_the_configuration`, `lockdown_caps_spilling_at_32_gib`.

## Gate list

```
docs/loop/gate.sh quick workbook_attach lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb
```

Perf, run alone on the development Mac:

```
cargo test -p quark-core --test workbook_node_footprint -- --ignored --nocapture five_workbook_nodes
```

Red now: `workbook_node_reads_its_sheets_from_the_attached_cache` and `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb` (plus the ignored perf case). All the others pass. fmt and clippy are clean.
