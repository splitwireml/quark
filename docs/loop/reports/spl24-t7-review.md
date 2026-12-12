# SPL-24 T7 review: delete a workbook cache with its last node

Worker: `spl24-t7-review`. Scope: the uncommitted diff in `runtime/catalog.rs`, `runtime/mount/workbook.rs`, `runtime/sources.rs`, `runtime/sources/tests.rs` and the new `runtime/sources/tests/workbook.rs`.

**Verdict: ship.** No P1, no P2. Three P3 notes, none needing a fix in T7.

## Checks

1. **Never deletes a cache still in use: holds.** `uses_cache` runs over `catalog.sources`, which is the flat list for every project, after the deleted node has been removed. It now finds workbook keys through the same `cache_key` the delete uses, so the two always agree.
   - **Same sheets:** an explicit list and `sheets: None` give the same key when they resolve to the same list, so both count.
   - **Sheet subsets:** a different list is a different key, so deleting a subset node never touches another subset's file. Covered by `deleting_other_nodes_leaves_workbook_caches_alone`.
   - **Renames:** the name is not part of the key. Key = canonical path + len + mtime + engine version + `xlsx:<sheets>`.
   - **Views and versions:** these are SQL inside engines. They hold no `SourceRecord` and no cache key, so no cache file belongs to them. A View on a deleted node breaks with or without T7, as it does for CSV nodes today.
   - **Failure direction:** if the key can't be computed (file missing, unreadable, `sheet_names` fails), the delete gets `None` and removes nothing. That leaves an orphan for eviction, which is the safe way to fail.
2. **Races: self-healing, P3-1.** The catalog lock covers removing the node, dropping its engines' `Arc`s from the map, and the "still used" decision. `remove_cache_files` runs after the lock is released, because the engines have to drop first, so the decision can be stale by then. If a confirm of the same workbook and sheets lands in that window, the new node can be registered while its file is unlinked.
   - **Default-project node:** its sheets are already copied into memory.
   - **Project workspace:** if it attached the file first, the open handle keeps working on Unix.
   - **Either way:** the next `ready_cache` sees `!is_ready` and imports again under `IMPORTING`. So the worst case is one extra import, never lost data or a node that stays broken.
   - **Import in flight:** the import writes `.partial` and renames only at the end, so the delete never removes a half-built file.
   - **Existing behaviour:** the CSV path has the same window today.
3. **Paths: holds.** The removed paths come from `key.final_path(cache_dir)`, which is `cache_dir/columnar/<sha256 hex>.duckdb`, plus its `.wal`. The user's path only feeds the hash.
4. **Test split: nothing lost.** HEAD had 9 tests. Now there are 12 in `tests.rs` and 1 in `tests/workbook.rs`, so 9 + 4 new = 13. `opening_an_oversized_workbook_node_is_422` moved verbatim and is now named `…::tests::workbook::opening_an_oversized_workbook_node_is_422`. The only lines removed from `tests.rs` are the moved test.
5. **Tests aren't vacuous: confirmed.** I ran two mutations in a scratch worktree, which is now removed:
   - **Delete always removes** (`.filter(|_key| true)`): `workbook_cache_shared_by_two_nodes_goes_with_the_second` and `cache_shared_with_another_source_survives_a_delete` go red.
   - **`uses_cache` without the workbook arm:** `workbook_cache_shared_by_two_nodes_goes_with_the_second` goes red.

## Findings

- **P3-1 (race window, noted).** See check 2. Failure scenario: a delete and a confirm of the same workbook and sheets run concurrently. The confirm reuses the ready file, then the delete unlinks it. The new node works from memory or from its open handle, and its next open imports again (one extra import, about the cost of a first confirm). It's the same as the CSV path today. No fix: closing the window would mean holding `IMPORTING` or the catalog across engine drops.
- **P3-2 (lock hold).** `uses_cache` now calls `cache_key` for every source while the catalog lock is held. For each workbook node with `sheets: None`, that opens the zip and reads its sheet names. Failure scenario: a catalog with many legacy all-sheets nodes on a slow or network volume makes delete hold the catalog lock longer. Before T7, `import_job` already ran canonicalize and stat for every source, so this adds only the zip read, and only for nodes without `sheets`. Note it, don't fix it.
- **P3-3 (stale key).** The key includes the xlsx mtime and size. Failure scenario: the user edits the workbook after confirming it, then deletes the node. Delete computes the new key, and the old cache file stays until eviction. CSV caches behave the same way. Cleanup only, never a wrong delete.

## Gate

`docs/loop/gate.sh quick runtime::sources::tests`: **GATE PASSED** (fmt, clippy, architecture tests, 13 source lifecycle tests).

Windows was not run. The open-engine test checks the file only on Unix, and the Windows path keeps `remove_with_retry`'s leave-for-eviction behaviour.
