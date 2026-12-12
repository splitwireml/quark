# SPL-24 T7 tests: delete a workbook cache with its last node

Tests added to `crates/quark-core/src/runtime/sources/tests.rs` (beside `delete_source`). No production code changed.

## Tests (4 red, all for the intended reason)

| Test | Covers | Red today at |
|---|---|---|
| `deleting_a_workbook_node_removes_its_cache_file` | Removed: one default-project node over S1+S2, delete, file gone, `.xlsx` kept (kind `xlsx`, not upload) | "the workbook cache outlived its only node" |
| `workbook_cache_shared_by_two_nodes_goes_with_the_second` | Shared: two nodes on one `workbook_key`; first delete keeps the file, second node reads 3 rows (live engine and after reopen); second delete removes it | last assertion only, the shared half already passes |
| `deleting_other_nodes_leaves_workbook_caches_alone` | Untouched: CSV and DuckDB node deletes leave 3 workbook caches; deleting one workbook node keeps another workbook's cache and the same workbook's cache for other sheets | "the deleted node's cache stayed" (the CSV/DB half passes) |
| `deleting_a_workbook_node_whose_cache_is_open_elsewhere` | Open engine: node in project `p`, workspace engine mounted (attaches the cache READ_ONLY) and held by a caller; delete succeeds, file gone on Unix, held engine still answers | "the cache outlived its only node" |

## Why it is red today

`delete_source` (`runtime/sources.rs:71`) finds the cache via `import_job`, which returns `None` for `.xlsx` (`scan_expression` has no xlsx arm), so no workbook cache is ever removed. The fix needs the workbook key (`workbook_key(source, sheets_of(source))`) in the delete path, and the "still used" check (`Catalog::uses_cache`) must also count workbook sources on the same key; today it only sees `import_job` keys.

## Open-engine finding (no design invented)

- A **default-project** workbook node's engine holds no file: `open_node` copies sheets into memory and DETACHes the cache (SEC-5).
- A **project** workbook node is mounted by the workspace engine, which `ATTACH … (READ_ONLY)`s the cache. `delete_source` drops the catalog's `Arc` of the workspace first, but a caller may still hold one.
- Today on macOS/Linux `remove_file` unlinks an open file fine; the held connection keeps reading until dropped. On Windows `remove_with_retry` fails twice, logs a warning and leaves the file for eviction. The test matches this: delete returns Ok, the file check is `#[cfg(unix)]`, the held engine still answers.
- T10 (read-only attach for nodes) will make default nodes hold the file too; the plan says T10 adds "T7's delete also works while the node is open", and this test is the pattern for it.

## Gate list

```
docs/loop/gate.sh quick runtime::sources::tests
```
Exact names: `runtime::sources::tests::deleting_a_workbook_node_removes_its_cache_file`, `runtime::sources::tests::workbook_cache_shared_by_two_nodes_goes_with_the_second`, `runtime::sources::tests::deleting_other_nodes_leaves_workbook_caches_alone`, `runtime::sources::tests::deleting_a_workbook_node_whose_cache_is_open_elsewhere`. The filter also runs the module's existing CSV cache-delete tests (`deleting_source_removes_cache_files`, `cache_shared_with_another_source_survives_a_delete`), which must stay green. Equivalent: `cargo test -p quark-core --lib runtime::sources::tests`.

fmt and clippy (`--all-targets`) are clean. Nothing committed.
