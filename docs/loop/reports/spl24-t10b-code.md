# SPL-24 T10b code: uploads can't be rewritten through an engine

Worker: spl24-t10b-code. All 8 red tests are green. I added one more test that pins the seal (below). The legitimate-operations list is still green, and so is T10a's. In `cargo test -p quark-core --locked` the only reds are T10's two: `workbook_node_reads_its_sheets_from_the_attached_cache` (lib) and `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb`.

## Mechanism

This is T10a's mechanism, extended to uploads. All the linking now lives in `runtime/mount/attach.rs`, in one function, `link_private`.

1. **Seal.** `register_upload` seals the file (`files::seal`) before it does anything else. That covers both upload routes and workbook staging. If the seal fails, the upload fails and the file is deleted, the same as any other failure. At startup, `files::tidy_uploads` (renamed from `remove_orphan_uploads`) deletes orphans as before and now also seals every upload that stays. A file it can't seal is logged and doesn't stop startup.
2. **Private link.** `attach::source_file(source, spill)` returns the path an engine reads a source through:
   - For `kind == "upload"`, a hard link in the engine's spill folder, named after the upload's file (`<uuid>.<ext>`).
   - For any other source, `source.source` itself. These are the user's own files, used in place (PRE-1), and unchanged.
   - Callers add a path to the allowlist only when it is `source.source`. So **no allowlist names an upload any more.** The spill folder is allowed as DuckDB's `temp_directory`.
3. **`link_private`** hard-links to `<name>.linking` and renames that over `<name>`. A link that a query is reading is replaced atomically, never left missing, and a file that SQL planted at the name is replaced too. `attach_alias` (caches) uses the same function.

### By engine kind

| Engine | Before | Now |
|--|--|--|
| Flat-file node, scanning | listed the upload | scans the link; lists nothing (a user's own file is still listed while it is scanned) |
| Flat-file node, cached | listed the upload | lists nothing; reads the cache link (T10a) |
| Workspace, CSV | listed every source file | scans the link at mount time; uploads are off the list |
| Workspace, `.xlsx` | listed the workbook | lists nothing; reads the cache link (T10a) |
| Workspace, uploaded `.duckdb` | listed the file and its `.wal` | ATTACHes the link READ_ONLY; its `.wal` can only land in the spill folder |
| Join, uncached side | listed the scanned file | scans the link |
| Join, `.duckdb` side | listed the file and its `.wal` | ATTACHes the link |
| Database node, uploaded `.duckdb` | opened the upload itself | opens the link. A new `EngineSpill::create` makes the folder before the connection opens, and `serve` then sets `temp_directory`; `configure_engine_spill` is now those two steps |

**Why it holds.** An engine can name only the link and the link's `.wal`.
- An in-place COPY or a read-write ATTACH of the link reaches the sealed inode, and the OS refuses it.
- A COPY that uses its temporary file renames over the link's name. That touches only the engine's own folder, and the folder goes when the engine drops.
- A planted `.wal` also lands in that folder.
- The upload's own path isn't allowed, so DuckDB refuses it before the OS is asked.

**R-1** (`attach_alias`). A cache already attached under its alias is reused, without relinking. That is the same no-op `ATTACH IF NOT EXISTS` gave before, but now nothing removes the working link first. So a same-key mount after eviction reads the attached cache. When the alias isn't attached, the function links fresh, and still fails closed with "could not link the cache".

## Test added (please rule)

`uploads/tests/link.rs::an_engine_cannot_rewrite_an_upload_through_its_link`. The 8 red tests attack the upload's own path, which is now refused by the allowlist, so none of them pins the seal.
- **Mutant:** with `seal(path)` in `register_upload` turned into a no-op, all 5 breach tests stayed green. Only `uploads_are_read_only_when_they_arrive` went red.
- **The new test:** it attacks the link directly, on a CSV node and a workspace with an uploaded `.duckdb`, with an in-place COPY and a read-write reopen after DETACH. Then it runs `check_upload`.
  - Under the mutant it goes **red**: both uploads change, and a fresh node and a re-import read `{'a': 666}`.
  - With the seal it is **green**.
- A read-write ATTACH of a CSV link succeeds even when the file is sealed, because DuckDB attaches it as an empty catalog. So that attempt is judged by the bytes, as in `upload_breaches`.
- To share helpers, `seal.rs` now marks 8 of them `pub(super)`. Nothing else in it changed.

Second mutant: with `source_file` returning `source.source` for uploads too (no link), `a_database_upload_cannot_be_rewritten` and `a_workspace_cannot_rewrite_its_uploads` go **red**.

## Gate

- `docs/loop/gate.sh quick uploads::tests:: uploads_are_read_only_when_they_arrive startup_seals_an_upload_saved_before_the_seal` plus every legitimate-operation filter from the tests report, plus `cache_seal lockdown join_engine cannot_write cannot_reopen joins deleting_ startup_seals orphan`: **GATE PASSED** (fmt, clippy `-D warnings`, architecture).
- `cargo test -p quark-core --locked --no-fail-fast`: lib 590 passed, 1 failed (T10's red), 1 ignored. In the integration targets, only `workbook_node_footprint` fails (T10's other red).
  - In one earlier full run, `charts::tests::cached_chart_reports_its_own_elapsed_time` failed. It is a timing assertion on an in-memory engine and touches no upload. It passed 3 of 3 times on its own, and passed in the final full run.

## Notes

- **Volumes.** A link needs the upload and the spill folder on one volume. The data folder (`uploads`) and the cache folder (`duckdb-tmp`) can be configured separately (`quark-dev-server` takes both). If they are on different volumes, every upload read fails closed with "could not link the upload". The defaults put both under the user's Library, which is one volume. A fallback (copy, or listing the sealed upload) would be a ruling for later. Uploads on FAT or exFAT have the same limit as P3-5.
- **Windows.** The new code is std only: `hard_link`, plus `rename` over a link that DuckDB may hold open. T10a's notes apply: DuckDB opens files with FILE_SHARE_DELETE, and std's Windows rename uses POSIX semantics where available. Not run here. Deleting a sealed upload relies on std ≥1.86 (L123, P3-1), as the delete tests cover.
- **Not touched:** the columnar import connection still reads the upload in place. No user SQL reaches that connection. PRE-1 (the user's own `.duckdb` and `.db` files) is unchanged.
- `docs/plans/2026-10-08-rust-desktop-parity.md:562` still names `remove_orphan_uploads` (historical plan; left alone).

## Files touched

Production:
- `runtime/mount/attach.rs`: `link_private` (new, shared), `source_file` (new), `attach_alias` (R-1: reuses an attached alias; links through `link_private`)
- `runtime/mount.rs`: workspace allowlist skips uploads; databases and scans go through `source_file`
- `runtime/engine.rs`: database node opens the link; flat node scans the link and lists only a user's own scanned file
- `runtime/joins.rs`: `mount_side` databases and scans through `source_file`
- `runtime/dirs.rs`: `EngineSpill::create` and `serve`; `configure_engine_spill` uses them
- `runtime/files.rs`: `tidy_uploads` (renamed) also seals
- `runtime/state.rs`: calls `tidy_uploads` (still 250 lines)
- `features/sources/uploads.rs`: `register_upload` seals first

Tests:
- `features/sources/uploads/tests/link.rs` (new)
- `features/sources/uploads/tests.rs`: `mod link;`
- `features/sources/uploads/tests/seal.rs`: 8 helpers made `pub(super)`
