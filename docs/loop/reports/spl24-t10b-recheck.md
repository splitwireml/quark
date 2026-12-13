# SPL-24 T10b recheck: security fixes (ledger L126)

Worker: spl24-t10b-recheck. Read-only, apart from this report. Scope: the uncommitted diff outside `docs/loop`, untracked tests included.

**Verdict: ship.** No P0, P1 or P2. P2-1, P3-2, P3-3 and P3-4 are fixed as L126 rules. The new `data/links/<uuid>` folder holds: no engine reaches another engine's links folder, its link or the upload, and nothing SQL plants changes what another engine reads. Both mutants I reran go red. **P3-1 is only half fixed:** a kept join whose side reads a columnar cache is not dropped, and that is the usual case once the background import finishes. A probe confirms it, and the fix is one line (R-1 below). It is P3, as the original was, so it doesn't block. I recommend taking the one line before the commit, because L126 ruled a fix. There are three new P3s, all fail-closed or unreachable from the app.

## L126 fixes

| Finding | Status | Evidence |
|--|--|--|
| P2-1, option (b) | **Fixed.** `EngineSpill` owns `duckdb-tmp/<uuid>` and `data/links/<uuid>`. Both are made together and removed in `Drop`. Upload links go in the links folder, and cache links stay in the spill folder. Every allowlist names link paths, never an upload. A failed link fails closed with the hard-link message. | Code; probe below; mutant M1 is red |
| P3-1 | **Partly fixed.** `remove_reading` matches `engine.source_files` only. A cached join side lists the cache file there, not the upload, so it isn't matched. See R-1. | Probe P2 |
| P3-2 | **Fixed.** `source_fingerprints` zeroes `changed_ns` only for paths in `engine.uploads`. User files keep ctime. | Mutant M2 is red |
| P3-3 | **Fixed (comment).** `link_private`'s doc states that the replace is safe on Unix and fails closed on Windows. | Code |
| P3-4 | **Fixed.** `source_file` calls `seal(&source.source)` before every upload link and fails closed (`could not seal the upload`). `an_unsealed_upload_outside_uploads_is_sealed_when_mounted` pins it. | Code; the fix report's mutant |

## The links folder

**Probe.** I ran it in a scratch worktree of HEAD plus this diff. It set up a workspace over `c1.csv` and `d1.duckdb` uploads, and a node over `n1.csv`, both on canonical roots. Every result below is DuckDB's actual reply.

- **Node → the workspace's links folder, and the uploads.** All of these were refused with "file system operations are disabled by configuration":
  - `read_csv` of the workspace's csv link;
  - an in-place COPY to that link, to a new name in that folder, and to its `d1.duckdb.wal`;
  - ATTACH of its database link;
  - `glob('data/links/*/*')`;
  - `read_csv` and `read_blob` of `uploads/c1.csv` and `uploads/d1.duckdb`;
  - a `../<other uuid>/c1.csv` traversal from the node's own folder.
- **Workspace → the node's link.** Read and COPY were both refused.
- **An engine → its own link.**
  - A default COPY is refused, because `tmp_<name>` isn't listed. This means SQL can no longer rename over a link, which closes the review's in-engine row.
  - An in-place COPY (`USE_TMP_FILE false`) fails with `Permission denied`, because of the seal.
  - COPY to `<link>.linking` is refused.
  - COPY with `PARTITION_BY` to the link name fails.
- **Allowlists.** The workspace's `allowed_paths` is exactly `[<ws links>/d1.duckdb.wal, <ws links>/d1.duckdb, <ws links>/c1.csv]`. Its `allowed_directories` is only its own `duckdb-tmp/<uuid>/`. The node's `allowed_paths` is `[<node links>/n1.csv]`.
- **Afterwards.** All three uploads are read-only, with `nlink=1` and the original bytes. `data/links/` is empty once the engines drop, and `uploads/` holds only the three uploads.

**Planting at a future link name, and racing the link.** A workspace lists all of its link paths before it mounts. So SQL can write to `<link>` (an in-place COPY) or `<link>.wal` before that source mounts.

- **A planted `<link>`** is replaced atomically by `link_private`'s rename, so the engine reads the upload.
- **A planted `.linking`** isn't possible any more, because that name isn't listed.
- **A write racing the rename** either lands in the planted inode that the rename discards, or opens the sealed inode after the rename and gets EACCES (probed). `hard_link` never writes through an existing name.
- **A planted `<link>.wal`** for a database upload is replayed by that workspace's READ_ONLY attach. This is in-engine only, the reach T10a accepted (L122). The main file is sealed, and the log is in the engine's own folder.
- **A planted directory** at the name makes the mount fail closed, as the review's P3-5 found.

**Removed on drop, and at startup.** `EngineSpill::drop` removes both folders and ignores NotFound. `AppState::load` empties `links/` with `duckdb-tmp` and `exports`. It does so before `tidy_uploads` and before any engine opens, so a crash leaves nothing that outlives the next start. The probe and `the_links_folder_goes_with_its_engine_and_at_startup` show both. A failed `EngineSpill::create` or a failed open drops the half-made pair.

**A second app instance.** I rate this P3 (N-1 below). Nothing guards against a second instance: there is no single-instance plugin and no lock file. A second instance's startup removes the first instance's `data/links/*`. It fails closed: no engine can read anything it shouldn't. The only reachable path names a folder that no longer exists, so a write there fails, and nothing else is listed.

**The `.wal` beside a database link is private.** It is `<links>/<uuid>/x.duckdb.wal`, and only that engine lists it: DuckDB adds it for the database node, and `database_paths(link)` adds it for workspaces and joins. No other engine can reach it (probed), and it goes with the folder.

## The ctime-free fingerprint

Dropping ctime can't serve a stale response after a legitimate change:
- Every upload is a new file, `uploads/<node id><ext>`, written once with `File::create_new`.
- `register_source` keeps the first publication for an id, so a node's file never changes under its engine, and the response cache is per engine.
- There is no replace route. A re-upload under the same name gets a new node id, so a new path, a new engine and an empty cache.
- After arrival, the only change to an upload's inode is the seal's chmod, which is ctime-only and exactly what P3-2 meant to ignore.
- An outside edit of an upload would change mtime or size, and an inode swap changes the inode. Hiding an in-place edit needs a sealed file to be unsealed and `touch -r` reset, which is tampering, not a legitimate change.
- Windows never had ctime or inode (`times` returns 0 for both), so it is unchanged.
- User files keep ctime: the test's chmod case is a miss.

## Mutants

I ran these in the scratch worktree. Each was applied alone, and then reverted (diffed against the main tree).

| Mutant (from the fix report) | Result |
|--|--|
| M1: links folder placed in the spill folder (`dirs.spill().join(id).join("links")`) | **Red:** `uploads_open_when_data_and_cache_are_on_different_roots` ("uploads linked under the cache root: […/duckdb-tmp/<uuid>/links/c1.csv, …/d1.duckdb …]"). `the_links_folder_goes_with_its_engine_and_at_startup` is also red. |
| M2: `print.changed_ns = 0` removed | **Red:** `a_second_engine_over_an_upload_keeps_the_cached_response`, `left: 3, right: 1` |

## Findings

### R-1 (P3): P3-1's fix misses kept joins that read a side from its columnar cache

- **Where:** `JoinSlots::remove_reading` (`joins.rs:52-58`) matches `engine.source_files`. For a cached side, `mount_side` pushes the cache file there, not the upload.
- **Failure scenario (probed):**
  1. Upload `alpha.csv` and `beta.csv`, and wait for both caches (the worker does this seconds after upload).
  2. Open and keep the join alpha × beta. Its `source_files` is the two cache files.
  3. Call `delete_source("default", "l1")`.
  4. The join is still kept, and `SELECT a FROM left_source.alpha` returns `[1]`. The join's cache link pins the deleted source's cache until four newer joins push it out, or until shutdown.

  This is the scenario P3-1 named, in its usual form. The fix covers it only before the import finishes.
- **Fix, one line:** also match `engine.uploads.contains(file)`. `open_join` sets `uploads` from both side records, cached or not, so this catches the deleted upload without matching other sources that share the cache. That sharing was the fix report's reason for not matching the cache. Add a cached variant of `deleting_a_source_drops_kept_joins_over_its_file`, using `started_with_worker` and `wait_until` on `cache_files`.

### N-1 (P3, new): a second instance sharing the data folder empties the first's links

- **Why:** `AppState::load` removes `data/links/` with no single-instance guard or lock. This happens on Linux or Windows, with `open -n` on macOS, or with `quark-dev-server --data-dir` pointed at the app's folder.
- **Failure scenario:**
  1. Instance A has a node scanning `sales.csv` through `links/<a>/x.csv`.
  2. Instance B starts and removes `links/`.
  3. A's next query on that node fails, because `read_csv` reopens the path. Its later mounts fail with "could not link the upload", since the folder is gone. Attached databases keep their open file and still work.
  4. A recovers only when it reopens those engines, or restarts.
- **Impact:** availability only, and fail-closed. The same sweep already hit A's `duckdb-tmp` before T10b. T10b widens it from cached reads to every uncached upload scan. Two instances already race on `registry.json`, so this setup is unsupported anyway.
- **Fix:** none now. If multi-instance matters, add a lock file in the data folder, and have the second instance skip the sweeps or refuse to start.

### N-2 (P3, new): startup deletes any existing `links/` folder in the data folder

- **Failure scenario:** someone points `QUARK_DATA_DIR` at a folder that already holds a `links/` of their own, such as `~/Documents`. The first start removes it.
- **Impact:** this is the same class as the existing orphan delete of `data/uploads/*`, and it needs the env var. I'm noting it, not proposing a fix. If one is wanted: sweep only `links/<32-hex>` entries.

### N-3 (P3, not reachable from the app): two upload records with the same file name share one link name

- **Where:** `read_path` names the link `links/<uuid>/<upload file name>`.
- **Failure scenario:**
  1. Two upload records point at different folders but carry the same file name. This needs a hand-edited or merged `registry.json`, such as the P3-4 moved-folder case together with a fresh upload.
  2. One workspace or join mounts both.
  3. The second `link_private` renames over the first's name, so the first source's scans read the second file.
- **Why the app never reaches it:** upload names are `<node id><ext>`, and ids are unique.
- **Impact:** the wrong rows, from the user's own data, with no boundary crossed.
- **Fix:** none now, or prefix the link name with the source id.

### Nit

`open_workspace` lists a link path for every upload. That includes workbook uploads and flat uploads whose cache is ready, and those are never linked. The entries are in the engine's own folder, so they're harmless.

## Windows

T10b adds no `#[cfg(windows)]` code, and I didn't re-run the cross-target clippy. The CI-only questions are the review's Check 5 items, now also covering `data/links/`:
- `CreateHardLinkW` from a read-only source (L122, still open);
- renaming the read-only `.linking` link;
- `remove_dir_all` of a links folder that holds read-only links.

## Gate

```
docs/loop/gate.sh quick uploads::tests:: uploads_are_read_only_when_they_arrive startup_seals_an_upload_saved_before_the_seal upload_registers_and_lists unreadable_upload_is_rejected_and_removed delete_releases_and_removes_file upload_over_two_megabytes_streams aborted_upload_leaves_no_file delete_routes staging_lists_sheets_in_workbook_order confirm_validates_the_selection discard_deletes_the_file deleting_source_removes_cache_files cache_shared_with_another_source_survives_a_delete register_source_skips_import_if_replaced_while_workspace_drops register_source_with_same_id_keeps_the_first_publication a_published_cache_is_evicted_and_imported_again evicted_cache_is_imported_again startup_never_rewrites_registry csv_export export_rejects_unknown_nodes_and_unrunnable_sql_without_a_file odd_column_names_survive_json_xlsx_and_parquet_exports cache_seal lockdown join_engine cannot_write cannot_reopen joins deleting_ startup_seals orphan volumes:: a_second_engine_over_an_upload_keeps_the_cached_response
```

**GATE PASSED** (a clean run, after the worktree was removed). fmt, clippy `-D warnings` and architecture are green.

| Filter | Passed |
|--|--|
| `lockdown` | 20 |
| `joins` | 18 |
| `uploads::tests::` | 14 |
| `join_engine`, `deleting_` | 7 each |
| `csv_export`, `cannot_write` | 5 each |
| `volumes::`, `cache_seal` | 4 each |
| `startup_seals`, `orphan` | 2 each |
| Each of the other 23 filters | 1 |

## Process note and housekeeping

- **The first gate run was discarded.** My scratch worktree builds shared `target/` with the main tree. Cargo writes dep-info with paths relative to the workspace, so a `-p quark-core --lib` build from the worktree takes the main tree's artifact hash (`quark_core-d8211fc37a8e4325`). The gate builds with `--workspace` under a different hash, so it never ran that binary. Even so, I threw away the gate run that overlapped my builds and reran it cleanly.
- **I deleted the contaminated artifact,** which was the worktree build with probe tests: its `deps/` files (about 244 MB) and its fingerprint folder. It rebuilds from the main sources on next use.
- **Advice for later workers:** use a separate `CARGO_TARGET_DIR` for worktree probes, or give the worktree build a probe-only cargo feature, as the review did.
- The scratch worktree is removed and pruned. The mutant backups are deleted.
- The main tree's `git status` outside `docs/loop` is unchanged.
- My scratchpad holds only the two gate logs.
