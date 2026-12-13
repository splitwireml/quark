# SPL-24 T10b fix: security review fixes (ledger L126)

Worker: spl24-t10b-fix. I made exactly L126's fixes. Nothing is staged or committed.

## P2-1, option (b): upload links live on the uploads' volume

- **`Dirs::links()`** is `data/links`.
- **`EngineSpill`** (`dirs.rs`) is reused, not copied. It now owns two folders, both named by one UUID:
  - `duckdb-tmp/<uuid>`, the spill folder, which also holds cache links;
  - `data/links/<uuid>`, which holds upload links.
  
  `create` makes both, and `Drop` removes both. Every holder (the engine, and result builds through `hold_spill`) keeps the links folder exactly as long as the spill folder, with no new lifetime code. `links()` returns the new folder.
- **Startup:** `AppState::load` empties and recreates `links/` together with `duckdb-tmp` and `exports`.
- **`mount/attach.rs`:**
  - `read_path(source, links)` gives the path an engine reads: `<links>/<upload file name>` for an upload, and `source.source` for a user's own file.
  - `source_file` seals, then links to that path (P3-4).
  - `link_private(file, link)` now takes the full link path. Caches still link in the spill folder (`attach_alias`, unchanged in behaviour).
- **Allowlists name the exact link paths, never the upload:**
  - **Flat node** (`engine.rs`): it lists the path it scans, which is the link for an upload.
  - **Join side** (`joins.rs`): it lists the link, plus `database_paths(link)` (link and `<link>.wal`) for a database upload.
  - **Workspace** (`mount.rs`): it locks down before mounting, so `open_workspace` lists `read_path`'s link paths up front, with `<link>.wal` for databases.
  - **Database node**: unchanged, `lock_down_dirs(&[])`. DuckDB allows its main file (the link) and that file's logs by itself, all in the links folder.
  - The old `if file == source.source` conditions are gone. A link and a user's own file are both listed by exact path.
- **Fails closed:** a failed link returns `could not link the upload: the data folder's file system must support hard links: <io error>`. The upload is never read in place. On the real-volume run below, the pre-L126 placement gave `…: Cross-device link (os error 18)`.
- **Side effect:** SQL can no longer plant at `<link>.linking`, or default-COPY over the link. The links folder isn't an allowed directory, and DuckDB's `tmp_<name>` isn't listed. This closes the in-engine reach of the review's P3-5 and of the "default COPY renames over the link" row for uploads.

## P3-1: `delete_source` drops kept joins over the file

`JoinSlots::remove_reading(file)` takes out every kept join whose `source_files` contain the deleted file. `delete_source` drops them with the other engines, outside the lock, before the file is removed.

A join whose side over that file was read from a columnar cache lists the cache, not the upload, so it isn't matched. Matching the cache would also drop joins over another source that shares that cache.

## P3-2: an upload's fingerprint leaves out ctime

- `Engine.uploads: HashSet<PathBuf>` holds the uploads among `source_files`. `registry::upload_files` sets it in the node, workspace and join paths.
- `source_fingerprints` zeroes `changed_ns` for those files. A user's own files keep ctime.
- I put `upload_files` in `registry.rs`, not `responses.rs`, so `responses.rs` stays at the 250-line architecture cap (it is at exactly 250).

## P3-3: doc comment

`link_private`'s doc now says: on Unix, a link that a query is reading is never missing. On Windows, std's rename can't replace a read-only file, and every link shares its sealed file's attribute, so replacing an existing link fails closed.

## P3-4: `source_file` seals before linking

`seal(&source.source)` runs before every upload link. It is idempotent: one `metadata` call when the upload is already sealed. On failure it errors with `could not seal the upload`.

## Tests

New tests are in `features/sources/uploads/tests/volumes.rs` (a new module), plus one in `runtime/cache/responses/tests.rs`. `seal.rs`'s `workbook_bytes` and `confirm_sheets` are now `pub(super)`, so the new module can reuse them.

| Test | Pins |
|--|--|
| `uploads_open_when_data_and_cache_are_on_different_roots` | P2-1. Data and cache are on separate roots. A csv, a database and a confirmed workbook upload each open as a node and in a workspace, and csv × database opens as a join; each read returns the expected rows. No file named after an upload exists anywhere under the cache root, and the csv and database links sit in `links/`. |
| `the_links_folder_goes_with_its_engine_and_at_startup` | P2-1. A stale `links/<id>/old.csv` is gone after load. A node's links folder is under `links/`, holds the link, and is removed when the engine drops. |
| `deleting_a_source_drops_kept_joins_over_its_file` | P3-1. The kept join over alpha is gone, and its links folder with it. The join over beta and gamma stays. |
| `a_second_engine_over_an_upload_keeps_the_cached_response` | P3-2. A second engine over a csv upload opens and then drops, and the node's cached response is still hit: 1 compute. A ctime-only change (chmod) to a user's own file still misses (Unix only, through `cfg!`, since other platforms carry no ctime). |
| `an_unsealed_upload_outside_uploads_is_sealed_when_mounted` | P3-4. A writable upload under `old-data/uploads/` escapes the startup seal and is read-only after `project_views`. |

**How the cross-volume case is checked:**
- **Simulated, always run.** Two temporary folders share a volume, so the test stands in for EXDEV: it asserts that no file under the cache root carries an upload's name. Any link placed under the cache root would cross volumes in production.
- **Real volume, run once here.** The test takes an optional `QUARK_TEST_CACHE_VOLUME`, which puts the cache root on another volume. I attached a 32 MiB APFS RAM disk (`hdiutil attach -nomount ram://65536` plus `diskutil erasevolume APFS`, mounted at `/Volumes/QuarkTestCache` on `disk5s1`, against the data volume `disk3s5`):
  - with the fix: **pass**;
  - with links moved back into the spill folder: **fail**, `could not link the upload: … Cross-device link (os error 18)`.
  
  The RAM disk is detached.

**One existing test changed, only its location:** `link.rs::an_engine_cannot_rewrite_an_upload_through_its_link` looked for the link at `spill.path().join(name)`. L126 moves it, so the test now reads `spill.links().join(name)`. Its attacks and assertions are unchanged, and it is green.

**Mutants.** Each was applied alone and reverted, and each turned its test red:

| Mutant | Red |
|--|--|
| Links folder placed inside the spill folder | `uploads_open_when_data_and_cache_are_on_different_roots` |
| `print.changed_ns = 0` removed | `a_second_engine_over_an_upload_keeps_the_cached_response` |
| `remove_reading` replaced by an empty Vec | `deleting_a_source_drops_kept_joins_over_its_file` |
| The seal in `source_file` removed | `an_unsealed_upload_outside_uploads_is_sealed_when_mounted` |
| `links/` left out of the startup sweep | `the_links_folder_goes_with_its_engine_and_at_startup` |

All of T10b's breach tests stay green: the six in `seal.rs` and `link.rs`.

## Gate

```
docs/loop/gate.sh quick uploads::tests:: uploads_are_read_only_when_they_arrive startup_seals_an_upload_saved_before_the_seal upload_registers_and_lists unreadable_upload_is_rejected_and_removed delete_releases_and_removes_file upload_over_two_megabytes_streams aborted_upload_leaves_no_file delete_routes staging_lists_sheets_in_workbook_order confirm_validates_the_selection discard_deletes_the_file deleting_source_removes_cache_files cache_shared_with_another_source_survives_a_delete register_source_skips_import_if_replaced_while_workspace_drops register_source_with_same_id_keeps_the_first_publication a_published_cache_is_evicted_and_imported_again evicted_cache_is_imported_again startup_never_rewrites_registry csv_export export_rejects_unknown_nodes_and_unrunnable_sql_without_a_file odd_column_names_survive_json_xlsx_and_parquet_exports cache_seal lockdown join_engine cannot_write cannot_reopen joins deleting_ startup_seals orphan volumes:: a_second_engine_over_an_upload_keeps_the_cached_response
```

**GATE PASSED.** fmt, clippy `-D warnings` and architecture (11 tests) are green. The first run hit the 250-line cap on `responses.rs`, which I fixed by moving `upload_files` to `registry.rs`.

**Full suite, `cargo test -p quark-core --locked --no-fail-fast`: all green, with no failures.**
- **Library:** 595 pass, and 2 are ignored (T10's).
- **All binaries together:** 699 pass, and 35 are ignored: T10's, plus perf_acceptance's 31 and workbook_node_footprint's 2.
- The charts timing flake (L116) didn't fire this run.

**`cargo clippy -p quark-core --all-targets --locked -- -D warnings`:** clean.

## Housekeeping

- The RAM disk is detached.
- The mutant backups are deleted, and every mutant is reverted. The diff was checked before and after.
- The gate logs are in my scratchpad only.
