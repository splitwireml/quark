# SPL-24 T10a code: cache files can't be written through an engine

Worker: spl24-t10a-code. All four red seal tests are green. `workbook_node_cannot_write_its_cache_or_reach_another_file` stays green. The legitimate writers stay green. The only reds left in `cargo test -p quark-core` are T10's own two tests: `workbook_node_reads_its_sheets_from_the_attached_cache` and `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb`.

## What DuckDB 1.5.4 actually does (read in its source, then confirmed by tests)

- **An attached file's log is always allowed.** `SET enable_external_access = false` adds every attached file to `allowed_paths`, along with its `.wal`, `.wal.checkpoint` and `.wal.recovery` (`custom_settings.cpp`, `EnableExternalAccessSetting::OnSet`). That is why the flat-file node and the join engine allowed the `.wal` even without it on their lists. It is also why an attached path stays allowed after DETACH.
- **A READ_ONLY attach made after lockdown needs the `.wal` on the list.** WAL replay opens `<path>.wal` through the access check, even when it doesn't exist (`wal_replay.cpp`). Taking `.wal` off the workspace's list failed every workspace mount with "Cannot access file …wal". I tested it.
- **The log's name is `<attach path>` + `.wal`** (`Path::AddSuffixToPath`).

So **`.wal` off the allowlist can't work**: any engine that can attach a file can write that file's log. **Refusing DETACH** doesn't help either, because DETACH has nothing to do with the log. DuckDB also has no setting that refuses DETACH.

## Mechanism: seal the file, and attach it through a private hard link

1. **Seal.** Every published cache is read-only on disk (`files::seal`, `Permissions::set_readonly(true)`): `0444` on Unix, the read-only attribute on Windows. The partial is sealed *before* the publishing rename, so no engine ever sees a writable final file. This applies to the columnar worker (`cache/columnar.rs`) and to the workbook import (`cache/workbook_import.rs`). Startup (`remove_stray_partials`) also seals any cache published before this change.
2. **Private link.** `mount/attach.rs::attach_alias` hard-links the cache into the engine's own spill folder (`duckdb-tmp/<uuid>/<key>.duckdb`) and attaches the link READ_ONLY. Every engine kind goes through it: flat-file node, workspace (columnar and workbook), join (both kinds), and the workbook node. The spill folder is already an allowed directory (DuckDB allows `temp_directory`), so **caches are on no allowlist any more**. The `.wal` entries are gone with them. Database sources keep their file and `.wal`, as before.

**Why it holds after DETACH.** After DETACH, the engine can name two paths: the link, and the link's `.wal`.
- A read-write ATTACH of the link opens the same inode, which is sealed, so the OS answers EACCES. Probed: `IO Error: Cannot open file "…/duckdb-tmp/<uuid>/<key>.duckdb": Permission denied`.
- `COPY … TO '<link>'` writes a temporary file and renames it over the *link name*. That replaces only the engine's private name; the cache bytes are unchanged (probed).
- A log planted at `<link>.wal` is in the engine's private folder. No other engine attaches that path, and `EngineSpill` deletes the folder when the engine drops.
- The shared `<cache>` and `<cache>.wal` aren't allowed at all, so COPY and ATTACH of them are refused by DuckDB's own check, before the OS is asked.

A hard link needs the same volume. The spill folder (`<cache>/duckdb-tmp`) and the caches (`<cache>/columnar`) are both under the cache folder, so they always are. If the link fails, the attach fails closed with "could not link the cache".

**New test.** I added `cache_seal::an_engine_cannot_reopen_its_cache_link_for_writing`. The four red tests attack `<cache>`, never the link, so without this test nothing pins the seal. **Mutation check:** with `seal` turned into a no-op, the new test fails and all 5 `cannot_write` tests still pass. The test plants `<link>.wal`, DETACHes, and tries a read-write ATTACH of the link plus a DELETE. It then checks that the cache bytes are unchanged and that a fresh node reads 2 rows.

## Legitimate writers

| Writer | Change |
|--|--|
| Import / publish | The partial is sealed, then renamed (rename doesn't need write access to the file) |
| `touch` (LRU) | Unix opens the file `read(true)`: its owner may set its times on a read-only fd. Windows already used `FILE_WRITE_ATTRIBUTES` access, which the read-only attribute doesn't block |
| Eviction, T7 delete, partial cleanup | `files::remove_file`: Unix deletes as before (the directory's mode governs). Windows retries a PermissionDenied on a read-only file by clearing the flag, and re-seals if the delete still fails (an open file) |
| Re-import | Unchanged. It runs only once the old file is gone |

## Platforms

- **macOS, Linux:** everything above, all tested here on macOS. Ceiling: a process running as root ignores `0444`. The app never runs as root (marked `ponytail:` in `seal`).
- **Windows:** the same mechanism. `set_readonly` sets the read-only attribute, which refuses a write open. `fs::hard_link` is `CreateHardLinkW`, which needs no privilege. Engine folders are removed with `remove_dir_all`. According to rust-lang/rust#134679, std's Windows `remove_dir_all` already deletes read-only files, without clearing the attribute the link shares. I haven't verified this. **Not run on Windows.** Two things only Windows CI will show:
  1. **Whether `CreateHardLinkW` accepts a read-only source.** I found no source that confirms or denies it. If it doesn't, every cache attach on Windows fails closed with "could not link the cache", and the seal and lockdown tests go red there.
  2. **A short unsealed window in `files::remove_file`.** For as long as the retried delete takes, the cache is writable. An engine that holds a link could use that window. It is a microsecond-scale window, and it happens only on a delete that Windows first refused.

## Changes to existing tests (please rule)

The seal makes a read-write open of a published cache fail, so four existing tests needed new setup. One of them also needed a new expected value:
- `cache::columnar::tests::import_matches_live_view` and `leftover_partial_is_ignored` opened the published cache with `Connection::open` (read-write). They now open it read-only (`open_sealed`). Assertions are unchanged.
- `engines::tests::set_modified_time` (used by `mounting_touches_the_cache_file`) now opens with `read(true)` on Unix, like `touch`. Assertions are unchanged.
- **`mount::tests::workspace_allow_list_is_exact`: the expected list changed.** It no longer contains `<cache>` and `<cache>.wal`, because caches are now on no allowlist. It is still an exact match, and the cache is still built, so the test now pins that the cache is *not* listed.

## Architecture gate

- `tests/workbook_node_values.rs`: lines 2 to 4 of its header are now `//` comments, so it opens with exactly one `//!` line.
- `runtime/sources/tests.rs` went from 435 to 275 lines. The six workbook-cache delete tests moved verbatim into `runtime/sources/tests/workbook.rs` (254 lines), next to their fixtures. Its purpose line now mentions them. Test names are unchanged.
- `runtime/mount.rs` reached 276 lines (cap 250), so the attach code moved to the new `runtime/mount/attach.rs` (mount.rs is now 235).

## Gate

- `docs/loop/gate.sh quick cannot_write cannot_reopen lockdown a_published_cache deleting_ cache_shared_with_another_source_survives_a_delete evicted_cache_is_imported_again import_matches_live_view node_engine_lists_sheets_as_tables eviction_removes_least_recent_over_cap two_workbook_nodes_on_one_key_read_one_cache join_engine cache_seal joins deleting_a_workbook_node leftover_partial_is_ignored mounting_touches_the_cache_file workspace_allow_list_is_exact`: **GATE PASSED** (fmt, clippy `-D warnings`, architecture, every filter).
  - I left out `workbook_attach`, which the brief listed. It matches T10's red `workbook_node_reads_its_sheets_from_the_attached_cache`. Its other three tests pass, and they are covered by `cannot_write` and `two_workbook_nodes_on_one_key_read_one_cache`.
- `cargo test -p quark-core --locked`: 580 of 581 lib tests pass. The only failures in the run are the two T10 reds named at the top (one lib, one in `workbook_node_footprint`); every other target passes.
- The Windows-only code (`#[cfg(windows)]` in `files.rs` and `columnar_key.rs`) wasn't compiled here.

## Out of scope, noted

A user's own `.duckdb` source is still attached READ_ONLY with its `.wal` allowed. That is the same log-planting shape, but the file belongs to the user, so it can't be sealed or linked. It is unchanged from before T10a. Worth a ledger line if it matters.

## Files touched

Production:
- `runtime/files.rs`: `seal`, `remove_file`
- `runtime/mount/attach.rs` (new): `attach_cache` and `attach_alias`, through a link
- `runtime/mount.rs`: workspace allowlist, `mount` passes the spill folder
- `runtime/mount/workbook.rs`: `allowed_paths` removed; link via the spill folder
- `runtime/engine.rs`: flat node
- `runtime/joins.rs`: `mount_side`
- `runtime/dirs.rs`: `EngineSpill::path`
- `runtime/cache/columnar.rs`, `runtime/cache/workbook_import.rs`: seal before publish
- `runtime/cache/columnar_files.rs`: startup seal, `remove_file`
- `runtime/cache/columnar_key.rs`: `touch` opens read-only

Tests:
- `runtime/engine/tests/cache_seal.rs`: the new test
- `runtime/cache/columnar/tests.rs`, `runtime/engines/tests.rs`, `runtime/mount/tests.rs`: as listed above
- `runtime/sources/tests.rs` and `runtime/sources/tests/workbook.rs`: the split
- `tests/workbook_node_values.rs`: the purpose line

Report: `docs/loop/reports/spl24-t10a-code.md`.
