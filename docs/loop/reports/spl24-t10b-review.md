# SPL-24 T10b review: upload seal (security)

Worker: spl24-t10b-review. Read-only, apart from this report.

**Verdict: ship.** There is no P1. In every engine kind, nothing an engine's SQL can reach changes an upload's bytes, or anything another engine reads. No allowlist names an upload or a cache. The only file still listed is a user's own attached database (PRE-1), and that is unchanged. Both mutants the brief names turn their tests red. One P2 needs a ruling: a hard link can't cross volumes, so if the data folder and the cache folder are on different file systems, no upload opens. That failure is closed, with no data at risk. There are five P3s, and none blocks the ship.

Scope: the uncommitted diff outside `docs/loop`, untracked tests included, and not the three T10 test files. Those are now committed, in the CI-fix commit `1ddc99f`. I ran the probes and mutants in a scratch worktree of `1ddc99f` plus this diff. It was built with a probe-only feature, so the main tree's test binary was never overwritten (the T10a review's process note). The worktree is removed.

## Check 1: uploads can't be changed

I probed these on this Mac, on canonical roots, with engines opened the way the app opens them. Each engine ran the attack list. Then every engine was dropped, and I checked each upload's bytes, inode and mode, the files beside it, and what a fresh node reads.

**Attacks on the upload's own path.** In every engine kind below, all of these were refused ("file system operations are disabled by configuration"):
- `COPY … (USE_TMP_FILE false)` and the default COPY over the upload;
- COPY to `.wal`, `.wal.checkpoint` and `.wal.recovery` beside it;
- `read_blob`, and ATTACH both read-only and read-write;
- `glob('<uploads>/*')`.

The engine kinds: a flat node (scanning, and cached), a database node over an uploaded `.duckdb`, a workbook node, a workspace (csv, confirmed `.xlsx` and uploaded `.duckdb`), and a join (an uncached csv side and an uploaded `.duckdb` side).

**Attacks on the engine's own link:**

| Attack | Result |
|--|--|
| `COPY … (USE_TMP_FILE false)` over the link | `Cannot open file`, in every engine: the csv link, the database link, the workbook cache link and the flat cache link. The OS refuses because the inode is sealed. |
| COPY to `.wal`, `.wal.checkpoint` or `.wal.recovery` beside the link | Written, in the engine's own spill folder only |
| DETACH, then a read-write ATTACH of the link | Database and cache links: `Cannot open file`. Database node: `Unique file handle conflict`, because the link is its main file. A csv link attaches as an empty catalog with a NULL path, and the file is untouched. |
| Default COPY over the link | Succeeds by renaming over the name. The engine's own view now reads 666, and the upload is untouched. This is in-engine only, the reach T10a's P3-2 accepted. |

**Afterwards, for every upload:**
- the bytes and the inode are the same, and it is read-only;
- nothing sits beside it (`uploads/` lists only the uploads);
- its link count is back to 1 once its engines drop;
- a fresh node reads the original rows.

`duckdb-tmp` is empty once the engines drop.

- **A file planted at a future link name.** In a workspace, SQL planted:
  - a CSV at `<spill>/c2.csv` and at `c2.csv.linking`;
  - a real DuckDB database holding 666 at `<spill>/d2.duckdb`, with a garbage `d2.duckdb.wal` beside it.

  Mounting c2 and d2 then read their real rows. A directory planted at `c3.csv.linking`, or at `c4.csv`, makes that mount fail closed with "could not link the upload". `mount_sources` then drops the workspace, and the retry mounts in a fresh folder.
- **The `.linking` temp name.** SQL can plant there, because it is the engine's own folder. It still can't reach the upload: `hard_link` never writes through an existing name (it fails with EEXIST), and `rename` only moves names inside the folder.
  - **Race probe**, 150 rounds: a reader connection looped a default COPY to `<name>.linking` and to `<name>` while the primary mounted. All 150 mounts failed with `File exists`. None read planted rows, and the upload never changed.
  - The worst case is in-engine. A swap between `hard_link` and `rename` makes this engine read its own planted file, which its SQL could already do by renaming over the link (the last table row). See P3-5.
- **Other engines.** No engine can name another engine's folder or `uploads/`: the attacks above were refused, and so were the T10a review's. SQL can't create symlinks or hard links.

## Check 2: no allowlist names an upload or a cache

The values come from `current_setting` inside each probed engine, and from the code.

| Call site | What it lists now |
|--|--|
| `engine.rs:146`, database node, `lock_down_dirs(&[])` | Nothing. DuckDB adds the main file and its three logs: for an upload that is the link in the spill folder, and for a user's own attached file it is that file (PRE-1, unchanged). |
| `engine.rs:179`, flat node | `[]` for an upload, scanning or cached. A cached node shows only DuckDB's own entries for the cache link, all in the spill folder. A non-upload flat file would be listed, but no route makes one: attach takes only `.duckdb` and `.db`. |
| `mount.rs:111`, workspace | Non-upload sources only: the user's own database and its `.wal` (PRE-1, unchanged). Probe: `[user_own.duckdb.wal, user_own.duckdb]`. |
| `joins.rs:88`, join | Non-upload sides only: the same PRE-1 pair (probed). An upload side lists nothing. |
| `mount/workbook.rs:71`, workbook node, `lock_down_dirs(&[])` | Nothing. |
| `cache/columnar.rs:199`, importer | The upload itself, unchanged. This connection runs no user SQL, only a fixed `CREATE TABLE data AS SELECT * FROM <scan>`. |
| `exports/copy.rs:38`, export writer | The exports folder, unchanged. It runs no user SQL. |

`allowed_directories` is the engine's own spill folder everywhere. PRE-1 is exactly as before T10b: the database node still opens an attached file in place, and workspaces and joins still list `database_paths` for it.

## Check 3: R-1

- **The same-key re-mount after eviction works.** `a_same_key_source_mounts_after_its_cache_is_evicted` is green. `attach_alias` finds the alias in `duckdb_databases()` and returns before it touches the link, so nothing removes the working link.
- **Replacing a link that another query is reading is safe on Unix.**
  - **Probe:** two sources over one 2,000,000-row upload, in one workspace. A query on another connection was running (`count`, `sum`, `count(DISTINCT md5(…))`). At 47 ms the second source mounted and called `link_private` on the same name. The query finished at 287 ms with the exact expected result.
  - Here both names are links to one inode, so POSIX `rename` does nothing: the old link stays, and `<name>.linking` stays in the spill folder until the folder goes. I checked this on this Mac. It is harmless, because the next `link_private` removes `.linking` first.
  - When the name holds a different file, such as a planted one (Check 1), the rename swaps it atomically, and a reader that has the old file open keeps reading it. Either way, a reader never sees the name missing.
  - On Windows the same replacement fails closed (P3-3). The app never reaches it: two sources never share an upload, because every upload gets its own UUID file and a cross join needs two different nodes (`features/joins/cross.rs:25`).

## Check 4: legitimate operations

| Operation | Status |
|--|--|
| Upload through both routes, the staged workbook, and confirm | The upload is sealed at arrival (`register_upload`, before staging or registering). If the seal fails, the file is deleted. `uploads_are_read_only_when_they_arrive` is green. |
| Uploading or replacing under the same name | Each upload gets a new UUID file, and the test checks that two `one.csv` uploads both read. There is no replace route: `register_source_skips_import_if_replaced_while_workspace_drops` is about an id, not a file. |
| Delete, on Unix | `unlink` ignores the file's mode. `deleting_` (6 tests) and `delete_*` are green. |
| Delete, on Windows (std 1.97.1) | `DeleteFileW` refuses a read-only file with ACCESS_DENIED. std then reopens it with DELETE access and POSIX-deletes it with `FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE` (`sys/fs/windows.rs:1298-1319`, `:857-863`). The attribute is never cleared. On FAT or exFAT that delete isn't supported and the upload leaks, but those volumes can't hold hard links either (P2-1). |
| Import and re-import | The importer reads the sealed upload by its own path, read-only. Sealing changes ctime, not mtime, so cache keys survive the startup seal and an upgrade causes no re-import. `check_upload`'s re-import, `a_published_cache_is_evicted_and_imported_again` and `evicted_cache_is_imported_again` are green. |
| Export | Touches no upload. `csv_export*`, `export_rejects_…` and `odd_column_names_…` are green. |
| Startup seal of old uploads | `tidy_uploads` runs in `AppState::load` before the worker and before any engine. The mutant below goes red without it. P3-4 covers what it doesn't reach. |
| Anything that wrote to an upload after arrival | None. The only writer is `store`'s `File::create_new`; I searched quark-core and src-tauri. The one pytest that rewrites an upload in place, `test_stats_cache_refreshes_changed_files_and_separates_nodes`, is `python_only`. |

## Check 5: Windows

- **The `#[cfg(windows)]` code.** T10b adds none. The two existing blocks, `ColumnarKey::touch` and `fixtures::set_modified_time`, are unchanged.
- **Clippy.** I compiled T10b's runtime code verbatim in a standalone crate over stubbed DuckDB types, under the workspace's lint table and `clippy.toml`:
  - all of `mount/attach.rs`, `files.rs` and `dirs.rs`, and `columnar_key.rs` with its `#[cfg(windows)]` block;
  - `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings` is clean, and so is the host run;
  - a deliberate `#[cfg(windows)]` lint fired only on the Windows run, which confirms that run compiled the Windows paths;
  - the target and `rust-src` were added for this and removed afterwards.

  The new tests use no platform-only items, so host clippy covers them. Clippy of the whole crate can't cross-compile, because libduckdb-sys needs MSVC (the CI-fix report hit the same).
- **What only CI can settle:**
  1. **`CreateHardLinkW` from a read-only source** (L122), still open, because run 48976489069 stopped at clippy (L125). T10b raises the stakes. Every upload read on Windows (csv node, workspace and join scans, database node and attach) now goes through a link, not just cached reads. If Windows refuses, no upload opens on Windows, though nothing leaks or unseals.
  2. Renaming the read-only `.linking` link to a new name. `MoveFileExW` is expected to rename a read-only source, and T10a's publish step relies on the same call.
  3. Deleting a sealed upload, through std's POSIX-delete fallback. The delete tests cover it.
  4. `remove_dir_all` of spill folders that hold read-only links (T10a).

## Check 6: the tests aren't vacuous

Each mutant was applied alone in the scratch worktree, and diffed back after its run.

| Mutant | Red | Stays green |
|--|--|--|
| A: `seal(path)` in `register_upload` made a no-op | `an_engine_cannot_rewrite_an_upload_through_its_link`, with 7 breaches: the in-place COPY through the csv link and the database link succeeds, both uploads change, a fresh node reads `{'a': 666}` or "not a valid DuckDB database file", and the re-import reads 666. Also `uploads_are_read_only_when_they_arrive`, where all 5 uploads and the confirmed workbook are writable. | The 6 `seal.rs` tests and `startup_seals_an_upload…`. As the code report says, `seal.rs` attacks the upload's own path, which no list names now. |
| A2: the seal in `tidy_uploads` made a no-op | `startup_seals_an_upload_saved_before_the_seal` (`runtime/state/tests.rs:187`) | `startup_seals_a_cache…`, `orphan`, and every upload test |
| B: `link_private` returns `file` itself (no link) | `a_database_upload_cannot_be_rewritten`, `a_workspace_cannot_rewrite_its_uploads`, `a_same_key_source…` (all three because the unlisted upload or cache path is refused at mount), the link test (`link.is_file()`), and T10a's four `cannot_write` tests, which show real breaches: COPY to `<cache>.wal` succeeds. | The flat-node, cached-node and join tests, `cannot_reopen`, and the route test |
| B3: B, plus uploads listed again in `open_workspace` (seal only, no link) | `a_database_upload_cannot_be_rewritten`, with exactly the planted `.wal` breaches: `node: COPY … TO 'uploads/d1.duckdb.wal' succeeded`, `workspace: … d2.duckdb.wal succeeded`, and both logs left beside the uploads | The csv flat-node and join tests |

So the seal on arrival is pinned by the link test and the route test, the startup seal by the state test, and the link by the database test and the T10a tests. B3 also shows that the seal alone protects csv-family uploads. Only databases need the link, because of their `.wal` (this matters for P2-1).

## Check 7: disk and lifetime

**Probe:** a node engine, a workspace and a kept join over uploads, then two deletes. The node engine and the workspace are dropped by `delete_source`, and their links go with their folders. The kept join is not dropped: its link held the deleted upload's inode (nlink 1), and the join still read its rows until shutdown, which removed the link.

- **Bounded.** A link pins a deleted upload only while some engine holds it:
  - in-flight queries and result builds, for as long as they run;
  - kept joins, at most `JOIN_LIMIT` = 4, each with 2 sides, until four newer joins push it out or the app quits.

  The startup sweep of `duckdb-tmp` clears anything a crash leaves.
- **What's new.** Before T10b, a join's uncached flat side held no file between scans, so a delete freed the space at once and the join's next query failed. Database sides (an open fd) and cached sides (the T10a link) already pinned. See P3-1.
- **No duplication.** A hard link costs no space, so links never grow disk use while the upload exists.

## Findings

### P2-1: an upload can't be linked across volumes, so no upload opens when data and cache are on different file systems

- **Where:** `link_private` (`attach.rs:80-87`). The link goes in the spill folder, under `dirs.cache`. Uploads live under `dirs.data`. Its doc comment says they sit "under the data folder beside it", which nothing guarantees:
  - the desktop app takes `QUARK_DATA_DIR` if it is set (`src-tauri/src/lib.rs:61-65`), with the cache still in `app_cache_dir`;
  - on Linux the defaults are `~/.local/share/<id>` and `~/.cache/<id>`, and the latter is sometimes its own mount, for example tmpfs;
  - `quark-dev-server` takes `--data-dir` and `--cache-dir`.

  macOS and Windows defaults share a volume. On Windows, `app_local_data_dir` and `app_cache_dir` are the same `%LOCALAPPDATA%` folder.

  A file system with no hard links fails the same way, even on one volume: FAT, exFAT and some network shares.
- **Failure scenario:**
  1. A user sets `QUARK_DATA_DIR` to an external drive, or runs Linux with `~/.cache` on tmpfs.
  2. They upload `sales.csv`. `add_upload` → `open_node_engine` → `hard_link` fails with EXDEV.
  3. The response is 400 `Could not open source: could not link the upload: Cross-device link (os error 18)`, and `register_upload` deletes the file.
  4. Every existing upload stops opening too, in nodes, workspaces and joins.

  Before T10b, all of this worked. It fails closed, and nothing unseals or leaks.
- **Fix, or a ruling.** Any of these works:
  - **(a)** On a link failure, a flat-file upload falls back to its own sealed path on the exact `allowed_paths` list. B3 shows the seal alone protects csv-family files: DuckDB lists no log for a scanned path, and `tmp_<name>` stays unlisted. A database upload keeps failing closed, or is copied into the spill folder, because listing it would allow `<upload>.wal`.
  - **(b)** Keep each engine's link folder on the uploads volume, for example under `data/`, and list the links by exact path.
  - **(c)** Rule that data and cache must share a volume, and document it.

  (a) is the smallest.

### P3-1: kept joins pin a deleted upload's space and keep serving its rows

- **Where:** `delete_source` (`sources.rs:71-103`) drops the node engine and the workspace, but not `catalog.joins`.
- **Failure scenario:**
  1. Join `alpha.csv` with `beta.csv`.
  2. Delete `alpha`.
  3. The join id still answers with alpha's rows, and alpha's disk space stays allocated until four newer joins evict the join, or until shutdown.

  This is bounded (4 × 2 sides). It is not new for database sides or cached sides; T10b extends it to uncached flat sides.
- **Optional fix, about three lines:** in `delete_source`, drop joins whose `source_files` contain the deleted file.

### P3-2: every link or unlink of an upload empties the response cache over it

- **Where:**
  - The response-cache key includes each source file's fingerprint (`runtime/cache/responses.rs:225-228`), and a fingerprint includes the inode's ctime (`changed_ns`, `responses.rs:45-73`).
  - `source_files` names the upload itself.
  - On this Mac, `link`, `rename` and `unlink` each change the inode's ctime (checked).

  So every `link_private` over an upload, and every engine drop that removes such a link, changes the key in every engine that reads that upload. Before T10b, an upload's ctime never changed after it arrived.
- **Failure scenario:**
  1. A user opens node `sales.duckdb` and asks for column stats, which are cached.
  2. They open a workspace that includes it. The mount links the upload.
  3. Back on the node, the same stats are computed again from cold.

  The same happens when that workspace, or a join over the upload, drops. It also happens when a flat node's uncached engine is replaced once its columnar cache is ready. The ctime changes come from engines that link the upload itself: any engine over a database upload, and an engine over a flat upload whose cache isn't ready, since a cached engine links the cache instead. Every engine over that upload pays, cached or not, because each key fingerprints the upload. Answers stay correct, because a changed key is a miss, never a stale hit. The cost is one recompute per engine opening or closing, not per query, and the dead entries age out of the 128-entry LRU.
- **Optional fix:** leave ctime out of an upload's fingerprint, because a sealed upload can't change in place, which is T10b's own claim. Keep it for the user's own files, which are never linked. Alternatively, accept the cost.

### P3-3: on Windows, `link_private` can't replace an existing link

- **Why:** std 1.97.1's `rename` is `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`, falling back to `FileRenameInfoEx` with `REPLACE_IF_EXISTS | POSIX_SEMANTICS` only (`sys/fs/windows.rs:1321-1390`). It never passes `FILE_RENAME_FLAG_IGNORE_READONLY_ATTRIBUTE`. Without that flag, Windows refuses to replace a read-only target ([FILE_RENAME_INFORMATION](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information); [FILE_RENAME_INFO](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_rename_info); Wine added the flag's check in 2023, [MR4020](https://list.winehq.org/archives/list/wine-gitlab@list.winehq.org/thread/XEAJYGGQK2YFF4FM2N6TY4G7FYMECXHU)). Every existing link is read-only, because it shares the sealed inode.
- **Failure scenario:** two sources over one upload file. The app can't make these; only a hand-edited registry could. One workspace mounts both, and the second mount fails with ACCESS_DENIED every time. An attacker-planted read-only name fails closed the same way.
- **Impact:** none in app flows. R-1 is safe on Windows only because of `attach_alias`'s early return, not because of the rename.
- **Fix:** comment only. The doc comment's "a link a query is reading is never missing" holds on Unix; on Windows the replace fails closed.

### P3-4: the seal covers only files directly in `uploads/`, and a failed startup seal only warns

- **Where:** `source_file` links any `kind == "upload"` record wherever its `source` points. `tidy_uploads` seals only the referenced files it finds in `dirs.uploads()`, and logs when a seal fails.
- **Failure scenario:**
  1. The data folder moves under `QUARK_DATA_DIR` on the same volume, with `registry.json` copied along. Its absolute paths still name the old `uploads/`.
  2. Those uploads are never sealed, and engines link them writable.
  3. SQL past the guard can then rewrite one in place through its link: `COPY … USE_TMP_FILE false`.

  The reach is the same as before T10b, when those files were listed. It needs a moved folder plus a guard bypass.
- **Optional fix, one line:** `source_file` calls `seal(&source.source)?` before linking. It is idempotent and costs one `metadata` call per mount. It fails closed, and it also covers a startup seal that failed.

### P3-5: an engine's own SQL can make its later mounts fail

- **Why:** a reader loops a default COPY to `<name>.linking`, and every later `link_private` in that workspace fails with EEXIST: 150 of 150 in the race probe.
- **Impact:** only that engine is affected. `mount_sources` drops it on the first failure, and the next workspace has a fresh folder.
- **Fix:** none needed.

## Gate

```
docs/loop/gate.sh quick uploads::tests:: uploads_are_read_only_when_they_arrive startup_seals_an_upload_saved_before_the_seal upload_registers_and_lists unreadable_upload_is_rejected_and_removed delete_releases_and_removes_file upload_over_two_megabytes_streams aborted_upload_leaves_no_file delete_routes staging_lists_sheets_in_workbook_order confirm_validates_the_selection discard_deletes_the_file deleting_source_removes_cache_files cache_shared_with_another_source_survives_a_delete register_source_skips_import_if_replaced_while_workspace_drops register_source_with_same_id_keeps_the_first_publication a_published_cache_is_evicted_and_imported_again evicted_cache_is_imported_again startup_never_rewrites_registry csv_export export_rejects_unknown_nodes_and_unrunnable_sql_without_a_file odd_column_names_survive_json_xlsx_and_parquet_exports cache_seal lockdown join_engine cannot_write cannot_reopen joins deleting_ startup_seals orphan
```

**GATE PASSED.** fmt, clippy `-D warnings` and architecture (11 tests) are green.

Passing tests per filter:

| Filter | Passed |
|--|--|
| `uploads::tests::` | 10 |
| `lockdown` | 20 |
| `joins` | 17 |
| `join_engine` | 7 |
| `deleting_` | 6 |
| `csv_export`, `cannot_write` | 5 each |
| `cache_seal` | 4 |
| `startup_seals`, `orphan` | 2 each |
| Each of the other 20 filters | 1 |

**Full quark-core suite.** The brief didn't ask for this; I ran `cargo test -p quark-core --locked --no-fail-fast`.
- **Library:** 589 of 590 tests pass, and 2 are ignored.
- **Integration binaries:** all green. 104 tests pass, and 33 are ignored: 31 in perf_acceptance and 2 in workbook_node_footprint.
- **The one failure:** `features::charts::tests::metric_formula_over_stable_columns_is_cached`, with "the formula is cached: 40.021 ms vs 59.973 ms". The T8 code report saw the same timing flake ("72.483 ms vs 91.091 ms"), and L116 ruled it pre-existing. T10b touches neither charts nor the response cache, and the test passed 5 times out of 5 when run alone.

I didn't run pytest or the frontend: the brief asks for the quick gate.

## Housekeeping

- The scratch worktree is removed.
- The standalone Windows crate is deleted. The `x86_64-pc-windows-msvc` target and `rust-src` are removed.
- The probe feature's quark-core artifacts are deleted from `target/`. They were one test binary and its objects, about 250 MB, plus the `quark-core-08aff64bb4e5c45e` fingerprint. No other artifact was touched.
- My scratch folder is empty, and the main tree's `git status` is the same as when I started.
