# SPL-24 T10a tests: cache files can't be written through an engine

Worker: spl24-t10a-tests. No production logic changed. The only non-test edit is visibility: `runtime/engine.rs` now declares `#[cfg(test)] pub(crate) mod tests;` so the join tests can reuse the attack helpers.

## Which engine kinds are breachable today, and how

I probed every engine that ATTACHes a cache, on canonical roots (`/var` → `/private/var`, per the T10 report), with SQL that gets past the SELECT-only guard. **All four kinds that attach a cache are breachable. Each test reports the same 5 breaches.**

| Engine | Cache | Breaches today |
|--|--|--|
| Flat-file node (`Engine::open_node`, `attach_cache`) | columnar | `COPY … TO '<cache>.wal'` succeeds and plants the log. After `DETACH`, `ATTACH '<cache>' AS rw_cache` (read-write) succeeds. **The cache `.duckdb` itself changes**, because DETACH/close checkpoints the read-write attachment into it. A fresh node then reads `[]` instead of the 2 original rows. |
| Workspace (`open_workspace` + `mount`, `attach_cache` / `workbook::attach_sheet`) | columnar, and workbook | `.wal` COPY, and read-write re-ATTACH after DETACH. The planted `.wal` survives the engine drop. A fresh node reads `[]`, because it replays the planted log. |
| Join engine (`AppState::open_join`, `mount_side`) | columnar, and workbook | Same as the flat-file node: `.wal` COPY, read-write re-ATTACH, the cache file changed, and a fresh node reads `[]`. |
| Workbook node (`mount/workbook.rs::open_node`) | workbook | **Not breachable today.** It copies the sheets into memory, DETACHes, then runs `lock_down_dirs(&[])`. Its test is green. T10 makes it attach the cache, so it would inherit the hole. |
| Database node | n/a | Opens the user's file `READ_ONLY` with an empty list, and attaches no cache. Out of scope. |

The mechanism is the same everywhere. `allowed_paths` lists `<cache>` and `<cache>.wal` (`mount::database_paths`), and that grants writes as well as reads. DuckDB also accepts a read-write `ATTACH` of a listed path once the read-only attachment is detached. Every refusal outside that holds: writes, DDL and `COPY` into the read-only catalog; `COPY` to the cache itself or to the folder; `ATTACH` of the `.wal`; a new database in the folder; every `SET`/`RESET`; reads of siblings, the workbook and other caches; and the folder glob.

**For the code worker.** Whatever ships has to keep `touch` working (it opens the file for writing, so a naive `0444` breaks eviction order silently, since the error is only logged at debug level), and has to keep eviction, re-import and delete working on a **published** file. The two new columnar tests below pin that.

## Tests

### Red today: T10a turns these green

| Test | File | Fails because |
|--|--|--|
| `workspace_cannot_write_an_attached_workbook_cache` | `src/runtime/engine/tests/workbook_attach.rs` | Un-ignored. 5 breaches: `.wal` COPY, planted log (twice), read-write re-ATTACH, and a fresh node reads `[]` |
| `flat_file_node_cannot_write_its_columnar_cache` | `src/runtime/engine/tests/cache_seal.rs` (new) | 5 breaches: `.wal` COPY, planted log, read-write re-ATTACH, cache file changed, fresh node reads `[]` |
| `workspace_cannot_write_an_attached_columnar_cache` | same | 5 breaches, as for the workbook workspace |
| `join_engine_cannot_write_an_attached_columnar_cache` | `src/runtime/joins/tests.rs` | 5 breaches, as for the flat-file node |

Every one of these fails on the breach list, never on setup. The flat-file caches are built by the real `ColumnarWorker` (`import_flat`) and the join caches by `queue_import`, so a fix applied when a cache is published is exercised.

I split the attack list out of `workbook_attach.rs` into `cache_seal.rs`, which keeps both files under the 400-line cap. The split adds three things:
- `cache_breaches` collects the breaches; it was `assert_cache_sealed`.
- `assert_cache_untouched` runs after the engine is dropped, so a checkpoint on close counts. It checks for planted `.wal`/csv/duckdb files and that the cache bytes are unchanged, then that a **fresh engine reads the original rows**.
- `cache_alias` now takes a `ColumnarKey`.

`workbook_node_cannot_write_its_cache_or_reach_another_file` now gets the fresh-engine check too, and it stays green.

### Legitimate writers: must stay green

| Writer | Tests |
|--|--|
| Flat import / publish | `cache::columnar::tests::import_matches_live_view`; also `import_flat` in the red tests |
| Workbook import / confirm | `cache::workbook_import::tests::node_engine_lists_sheets_as_tables`; T10's `two_workbook_nodes_on_one_key_read_one_cache` |
| Re-import after eviction | workbook: `evicted_cache_is_imported_again`; flat: **new** `cache::columnar::tests::a_published_cache_is_evicted_and_imported_again` (two real imports, then startup with a cap of 0 evicts the older one, the same key imports again and reads 1 row) |
| Mark as used (`ColumnarKey::touch`, for LRU) | **new** `cache::columnar::tests::a_published_cache_can_still_be_marked_as_used` (backdates a real published cache, then `touch` must move its mtime forward) |
| Eviction | `eviction_removes_least_recent_over_cap` (stand-in files), plus the new evict test (a real file) |
| T7's delete | `sources::tests::deleting_source_removes_cache_files`, `cache_shared_with_another_source_survives_a_delete`, `deleting_a_workbook_node_removes_its_cache_file`, `deleting_a_workbook_node_whose_cache_is_open_elsewhere`, `deleting_a_workbook_node_while_its_own_engine_holds_the_cache`, `deleting_other_nodes_leaves_workbook_caches_alone` |
| SEC-5/6 already in place | `runtime::engine::tests::lockdown::*`, `runtime::dirs::tests::lockdown_*` |

## Gate list

```
docs/loop/gate.sh quick cannot_write lockdown a_published_cache deleting_ cache_shared_with_another_source_survives_a_delete evicted_cache_is_imported_again import_matches_live_view node_engine_lists_sheets_as_tables eviction_removes_least_recent_over_cap two_workbook_nodes_on_one_key_read_one_cache join_engine
```

`cannot_write` matches exactly the 5 seal tests (the 4 red ones plus the workbook node's). The list leaves out T10's own red tests: `workbook_node_reads_its_sheets_from_the_attached_cache` and the footprint tests.

**The gate's architecture step is red today, and not because of T10a.** It fails on two uncommitted T10-tests files:
- `tests/workbook_node_values.rs` must open with exactly one `//!` purpose line.
- `src/runtime/sources/tests.rs` is 435 lines, over the 400-line cap. T10-tests added 39 lines to it.

I left both alone because they are outside my brief. One of them needs fixing before any gate passes.

fmt and clippy (`-D warnings`) are clean.
