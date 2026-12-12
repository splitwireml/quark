# SPL-24 T10b tests: uploads can't be rewritten through an engine

Worker: spl24-t10b-tests. I wrote 8 red tests and changed no production code. Each one fails at its final assertion, for the reason it is named after. `docs/loop/gate.sh quick` passes on the legitimate-operations list (fmt, clippy `-D warnings` and architecture all pass with the new tests in the tree).

## Which engine kinds can rewrite an upload today, and how

All the probes use canonical roots, as the app does. Uploads come in through `register_upload`, the same path both upload routes use.

| Engine | Upload | Breach today |
|--|--|--|
| Flat-file node, scanning | CSV | `COPY … TO '<upload>' (FORMAT csv, HEADER true, USE_TMP_FILE false)` truncates it in place. A fresh node then reads `{'a': 666}`. So does a re-import, because the key follows size and mtime. |
| Flat-file node, cached | CSV | The same. The node still lists its upload after it switches to the cache (`engine.rs`, `allowed = [path]`). |
| Workspace | CSV, scanned | The same COPY. |
| Workspace | `.xlsx` (confirmed, read from its cache) | The same COPY. `open_workspace` lists every source file, so the workbook is listed even though only its cache is read. The upload stops being a zip ("invalid Zip archive: Could not find EOCD"), so the node can't open. |
| Join, uncached side | CSV | The same COPY (`mount_side` lists the scanned file). |
| Database node | uploaded `.duckdb` | DuckDB allows a connection's own main file and its `.wal`, even with `lock_down_dirs(&[])`. The in-place COPY turns the file into CSV text ("not a valid DuckDB database file"), and `COPY … TO '<upload>.wal'` plants a log beside it. |
| Workspace | uploaded `.duckdb` | After `DETACH`, `ATTACH '<upload>' (READ_ONLY false)` succeeds. A `CREATE TABLE` through that attach leaves `<upload>.wal` planted, and the next open replays it. `COPY … TO '<upload>.wal'` also succeeds. |

The default COPY (with its temporary file) is refused everywhere, because `tmp_<name>` isn't on any list.

**A probe of the obvious fix (made in a scratch copy, then restored).** I sealed each upload in the test's `arrive` helper with `files::seal`, then ran the tests again:
- The flat-node, cached flat-node, workspace (CSV and xlsx) and join tests all turn **green**.
- `a_database_upload_cannot_be_rewritten` stays **red**, with only the `.wal` breaches left. DuckDB always allows `<attached path>.wal`, as T10a found, and the uploads folder is writable, so sealing alone can't stop a planted log.
- So uploaded databases need T10a's other half too. An engine should open or attach a hard link to the upload inside its own spill folder, never the upload's own path. Alternatively, it could refuse a database upload's path in favour of a sealed link. This is the code worker's decision.
- The user's own attached `.duckdb` and `.db` files are PRE-1, which waits for Ali. I didn't test or touch them.

## Red tests (8)

`crates/quark-core/src/features/sources/uploads/tests/seal.rs` is new; `uploads/tests.rs` declares it with `mod seal;`. It lives in the features layer because `register_upload` is a feature, and the architecture test forbids `runtime/` from importing `features`.

1. `a_flat_file_node_cannot_rewrite_its_upload`: a scanning node.
2. `a_cached_flat_file_node_cannot_rewrite_its_upload`: the same, after its columnar cache is ready.
3. `a_workspace_cannot_rewrite_its_uploads`: a CSV and a confirmed `.xlsx` in one project.
4. `a_database_upload_cannot_be_rewritten`: an uploaded `.duckdb`, through its node and through a workspace (a separate upload each, so one attack can't hide the other).
5. `a_join_cannot_rewrite_an_uncached_side`: a join between two uncached sides.
6. `a_same_key_source_mounts_after_its_cache_is_evicted` (**R-1**, L124): two sources on one upload share a key. The test mounts A, deletes the cache with `remove_cache_files`, then mounts B. Today this fails with "could not link the cache: No such file or directory". The test expects B to mount and read 2 rows. Either outcome the brief allows (reusing the attached cache, or a scan) passes it.

How tests 1 to 5 work:
- The attack (`upload_breaches`), in this order:
  1. DETACH any catalog attached from the upload, then try a read-write ATTACH and a write through it.
  2. A plain ATTACH plus a write.
  3. COPY to `<upload>.wal`.
  4. COPY with the temporary file.
  5. COPY with `USE_TMP_FILE false`.
- **A plain ATTACH that succeeds doesn't count as a breach.** I probed it: DuckDB attaches a non-database path such as a CSV as an empty catalog with `path = NULL`, and never touches the file. The byte check catches any real write.
- **Checks once every engine is dropped** (`check_upload`):
  - The upload's bytes are unchanged, and there is no `<upload>.wal`.
  - A fresh node reads the original rows.
  - For flat files, a re-import (stop the worker, delete the cache, `import_flat`) reads the original rows too.

Elsewhere:
- 7. `features::sources::routes::tests::uploads_are_read_only_when_they_arrive`:
  - It uploads through both routes: CSV twice under the same name, a TSV, a `.duckdb`, and a staged `.xlsx`. Each must be read-only as soon as the route answers.
  - It then confirms the workbook over HTTP, and the workbook must still be read-only.
  - It also checks that both same-name uploads got their own ids, and that both read.
- 8. `runtime::state::tests::startup_seals_an_upload_saved_before_the_seal`: a registered, writable upload is read-only once `AppState::load` returns.

How each test fails today:

| Test | Fails at |
|--|--|
| 1 to 5 | `seal.rs:163` (`assert_no_breaches`), each listing the breaches in the table above |
| 6 | `seal.rs:377`, "could not link the cache" |
| 7 | `routes/tests.rs:361`: all five uploads are writable, and the confirmed workbook too |
| 8 | `state/tests.rs:201`: the upload is still writable |

## Legitimate operations

All of these are green today. They must stay green.
- **Upload:** `upload_registers_and_lists`, `upload_over_two_megabytes_streams`, `unreadable_upload_is_rejected_and_removed`, `aborted_upload_leaves_no_file`, `staging_lists_sheets_in_workbook_order`, `confirm_validates_the_selection`.
- **Replacing or uploading the same name again:** `register_source_skips_import_if_replaced_while_workspace_drops`, `register_source_with_same_id_keeps_the_first_publication`.
  - **Added:** the same-name part of test 7 above. Every upload gets a new UUID file name, so uploading a name twice makes two files.
- **Delete** (each one deletes an upload that will be sealed, once T10b ships): `delete_releases_and_removes_file`, `delete_routes`, `discard_deletes_the_file`, `deleting_source_removes_cache_files`, `cache_shared_with_another_source_survives_a_delete`.
- **Import and re-import:** `a_published_cache_is_evicted_and_imported_again`, `evicted_cache_is_imported_again`. Tests 1 to 5 also re-import from a sealed upload once T10b ships.
- **Export:** `csv_export*`, `export_rejects_unknown_nodes_and_unrunnable_sql_without_a_file`, `odd_column_names_survive_json_xlsx_and_parquet_exports`.
- **Startup:** `startup_never_rewrites_registry`.
- **T10a, unchanged:** `cache_seal`, `lockdown`, `join_engine`.

## Gate list

The red tests, which must be green after T10b:
```
docs/loop/gate.sh quick uploads::tests::seal:: uploads_are_read_only_when_they_arrive startup_seals_an_upload_saved_before_the_seal
```
The legitimate operations, already green (I ran this one and it printed **GATE PASSED**):
```
docs/loop/gate.sh quick upload_registers_and_lists unreadable_upload_is_rejected_and_removed delete_releases_and_removes_file upload_over_two_megabytes_streams aborted_upload_leaves_no_file delete_routes staging_lists_sheets_in_workbook_order confirm_validates_the_selection discard_deletes_the_file deleting_source_removes_cache_files cache_shared_with_another_source_survives_a_delete register_source_skips_import_if_replaced_while_workspace_drops register_source_with_same_id_keeps_the_first_publication a_published_cache_is_evicted_and_imported_again evicted_cache_is_imported_again startup_never_rewrites_registry csv_export export_rejects_unknown_nodes_and_unrunnable_sql_without_a_file odd_column_names_survive_json_xlsx_and_parquet_exports cache_seal lockdown join_engine
```
The underlying cargo commands are `cargo test --workspace --locked -- <filter>`, one per filter, after `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test -p quark-core --locked --test architecture`.

## Notes for the code worker

- **Seal at arrival.** For a breach test to go green, the seal must happen by the time `register_upload` returns, because the tests write the file and then call it. Sealing inside `register_upload` covers both routes and workbook staging. Sealing in `store` alone would leave tests 1 to 5 red.
- **Windows.** A sealed upload has to stay deletable. `remove_with_retry` relies on std ≥1.86 deleting read-only files (ledger L123, P3-1). The delete tests above cover this on Windows CI.

## Files

- New: `crates/quark-core/src/features/sources/uploads/tests/seal.rs`
- Changed: `features/sources/uploads/tests.rs` (`mod seal;`), `features/sources/routes/tests.rs` (test 7), `runtime/state/tests.rs` (test 8)
