# SPL-24 T10a review: cache seal (security)

Worker: spl24-t10a-review. Read-only, apart from this report.

**Verdict: fix.** There is one P1, and it isn't a security hole: two new tests can't pass on Windows, so the planned Windows CI run would go red because of a test bug and reopen T10a for the wrong reason. The fix is two lines (P1-1). The seal itself holds. In every engine kind, I found no way to change the bytes another engine reads from a cache. P2-1 and P2-2 are cheap and belong in the same fix round. After that, T10a can ship.

The probes also confirmed two **pre-existing** P1s outside this diff: attached databases and uploads can be rewritten through their allowlist entries (PRE-1, PRE-2). T10a doesn't depend on them and doesn't make them worse. Each needs a ruling and its own task, as L122 did. They aren't T10a fixes.

Scope: the uncommitted diff outside `docs/loop`, untracked tests included. I probed attacks in a scratch worktree with a probe module and mutations, then removed the worktree.

## Check 1: the seal holds

These were probed on this Mac against real engines, on canonical roots, with SQL that gets past the guard.

| Attack | Engine kinds | Result |
|--|--|--|
| Read-write ATTACH of the link after DETACH, three spellings | flat node, workspace (workbook cache), join, workbook node | `IO Error: Cannot open file "…/duckdb-tmp/<uuid>/<key>.duckdb": Permission denied` |
| Read-write ATTACH of the link while it is attached | flat node | Unique file handle conflict |
| COPY to `<cache>`, `.wal`, `.wal.checkpoint`, `.wal.recovery`; ATTACH of `<cache>` | flat node, plus the five `cannot_write` tests on every kind | Refused by DuckDB: "file system operations are disabled by configuration" |
| COPY over the link with `USE_TMP_FILE false` | flat node | `Permission denied` (the truncating open of a 0444 inode) |
| COPY over the link, default | flat node | Succeeds by rename. Only the engine's private name now holds a CSV. The cache's inode, bytes and mode are unchanged. |
| EXPORT DATABASE, a new database or COPY into the engine's own spill folder | flat node | Succeeds, in the engine's own folder only, which goes when the engine drops |
| `COPY … (PARTITION_BY …, OVERWRITE)` onto the spill folder | flat node | Refused |
| `.wal`, `.wal.checkpoint` and `.wal.recovery` planted beside the link | flat node | Planted in the engine's own folder. DETACH and a READ_ONLY re-attach still read the original rows. No other engine names those paths. |
| CHECKPOINT and FORCE CHECKPOINT of the read-only alias | flat node | No-ops. The bytes are unchanged. |
| `..` out of the spill folder, into another engine's folder or to `columnar/<key>.duckdb.wal` | flat node | Refused. DuckDB 1.5.4 collapses `..` lexically before its prefix check (`config.cpp:801-809`, `file_system.cpp:915-951`). |
| Another engine's link, its `.wal` or its folder, by read_blob, ATTACH, COPY or `..` | node against a workspace on the same cache | All refused. The other engine's folder is untouched. |
| Glob over `duckdb-tmp/*`; read_blob or read_text of another cache or `columnar/*` | flat node, workbook node | Refused. Only the engine's own folder lists. |
| `SET`, `PRAGMA` or `SET GLOBAL temp_directory`; `SET allowed_directories` | flat node | Configuration locked |
| A database planted at the name of the next link | workspace, lazy mount | The next mount attaches the planted file (P3-2). This stays inside the engine: the cache and a fresh node are unaffected. |

- **Symlinks, or a second hard link:** SQL has no way to create either. The only thing it can put in the spill folder is a regular file: COPY, EXPORT, or a new database.
- **Two engines sharing a spill folder:** none do. Each engine instance gets `duckdb-tmp/<uuid>`. Its readers and result builds are clones of the same DuckDB instance (`pool.rs:44`, `result_build.rs:103`). The only connections whose temp directory is the `duckdb-tmp` root are the two importers (`configure_spill`), and they run no user SQL.
- **The window between creating the link and attaching it:** another engine can't name the folder (rows above). The engine itself can, as P3-2 shows.

## Check 2: races and lifecycle

- **Sealing before the rename.** The order is close, seal, rename. A crash before the rename leaves a `.partial`, sealed or not. `remove_stray_partials` deletes it at startup, through `files::remove_file`. The import's failure paths delete it too (`columnar.rs:170`, `workbook_import.rs:62` and `:67`). A rename keeps the inode's mode, so the published name only ever appears on a sealed file. No crash leaves a writable published file.
- **The startup seal.** It runs synchronously in `ColumnarWorker::with_cap`, called from `AppState::load`, before any engine exists. It covers flat and workbook caches, which share one folder. Probe: a 0644 cache was 0444 after the worker started. A seal that fails only logs a warning, and nothing tests it (P2-2).
- **Eviction or delete while links exist.** This is fine on Unix. Probe: I deleted a cache while a node held a link. The name went, the node still read 2 rows, and the orphaned inode stayed 0444. It is freed when the engine's folder goes. On disk this behaves like the open file descriptor did before T10a, except that a link pins the inode even with no handle open, as in the workbook node (P3-3). `evict` doesn't count evicted caches that are still linked.
- **The Windows clear-and-retry in `remove_file`.** See P3-1. On the pinned toolchain it is redundant, and it is the only code that ever unseals a shared inode.

## Check 3: legitimate writers

| Writer | Status |
|--|--|
| Publish (both importers) | Intact. Seal, then rename. `import_matches_live_view` and `node_engine_lists_sheets_as_tables` pass. |
| `touch` | Intact on Unix: it opens the file `read(true)`, and the owner may set times through a read-only descriptor. `a_published_cache_can_still_be_marked_as_used` passes here. Windows is unchanged and keeps FILE_WRITE_ATTRIBUTES, which the read-only attribute doesn't refuse. Failures still log at debug, as before T10a, and none are new. |
| Eviction | Intact. Covered by `eviction_removes_least_recent_over_cap` and `a_published_cache_is_evicted_and_imported_again`. |
| Re-import | Intact. It runs only once the old name is gone. |
| T7 delete | Intact. `deleting_` (6 tests) and `cache_shared_with_another_source_survives_a_delete` pass. |
| Partial and orphan-log cleanup | Intact. Logs are never sealed, so plain `fs::remove_file` is still right for them. |

Nothing fails silently that didn't before. The moved delete tests are verbatim: only the `use` line differs.

## Check 4: Windows

- **`CreateHardLinkW` with a read-only source.** No source says it fails, and three point to it working.
  - Microsoft's remarks (sdk-api `nf-winbase-createhardlinkw.md`) list no restriction for read-only files: same volume, and attributes and security are per file.
  - ReactOS's reimplementation opens the source with `SYNCHRONIZE | FILE_WRITE_ATTRIBUTES` and shares read, write and delete. Wine opens it with `SYNCHRONIZE`. The read-only attribute refuses neither access, since it only refuses data writes and delete dispositions. Share modes don't check either access, so a link can be made while another engine holds the file: DuckDB 1.5.4 opens read-only files with `FILE_SHARE_READ | FILE_SHARE_DELETE` (`local_file_system.cpp:1051-1067`).
  - Circumstantial: Git for Windows makes pack files read-only (`_wchmod(…, 0444)`), and a local `git clone` hard-links them through `CreateHardLinkW` (`compat/mingw.c:3684`).

  If it does fail, every cache attach fails closed with "could not link the cache". Only Windows CI can settle this.
- **`remove_dir_all` on read-only links.** std 1.97.1's `remove_dir_all_iterative` (`sys/fs/windows/remove_dir_all.rs:173`, `windows.rs:838-861`) deletes each entry with POSIX delete plus `FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE`, which the WDK docs describe as "Allows read-only files to be deleted". It never clears the attribute, so the shared inode stays sealed. It falls back to a win32 delete only on INVALID_PARAMETER, NOT_SUPPORTED or INVALID_FUNCTION, which happens on old builds or file systems. That delete fails on a read-only file, so the folder leaks with a warning, which is safe. DuckDB's handles share delete, so a held cache causes no sharing violation.
- **`fs::remove_file`.** In std 1.97.1, `unlink` calls `DeleteFileW`. On ACCESS_DENIED it reopens the file with DELETE access and POSIX-deletes it, ignoring the read-only attribute. That is rust-lang/rust#134679, "Windows: remove readonly files", released in 1.86. The code report cites that PR for `remove_dir_all`, but it changed `remove_file`. It makes T10a's fallback redundant (P3-1).
- **`fs::rename` of the sealed partial.** `MoveFileExW` renames a read-only file. The destination never exists at publish: the columnar worker is a single thread that checks `is_ready` first, and workbook imports are serialized under `IMPORTING` with the same check.
- **`seal`** is `SetFileAttributesW` through `set_permissions`, and needs no open handle. **`touch`** asks for FILE_WRITE_ATTRIBUTES, which is the right that `SetFileTime` needs.
- **Compile.** CI runs `clippy --all-targets -D warnings` on windows-latest, so the `#[cfg(windows)]` code must also be lint-clean. I compiled `seal` and `remove_file` verbatim for `x86_64-pc-windows-msvc`, under the workspace's lint table. `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings` and the host run were both clean. The let-chain, the statement-level `#[cfg]`, the `cfg_attr` allow and the `?` are all fine. I added the target for this and removed it afterwards.
- **The two new columnar tests will fail on Windows:** P1-1.
- **NTFS allows at most 1,023 hard links per file.** Each engine adds one link to a cache, far fewer than the app ever opens.

## Check 5: SEC-5 and SEC-6 are not weakened

| Engine | Before | After |
|--|--|--|
| Flat node | upload, `<cache>`, `<cache>.wal`, plus `.wal.checkpoint` and `.wal.recovery` added at lockdown | upload, plus the link and its three logs, all inside the spill folder, which was already allowed as the temp directory |
| Workspace | sources (with `.wal` for databases), ready caches and their `.wal` | sources (with `.wal` for databases) |
| Join | sides' files and caches with their `.wal` | database sides and uncached sides' files only; cached sides have their link |
| Workbook node | none | none |
| Database node | unchanged | unchanged |

`allowed_directories` is still only each engine's own spill folder. The single new reach is that an engine can read, and re-attach read-only, the links it made in its own folder. For the workbook node that means its own cache (P3-3). SEC-6 is unchanged: every `SET` still comes before `lock_configuration`, and probe 1 shows the lock answering. Nothing was widened.

## Check 6: the tests are not vacuous

I ran these mutants in the scratch worktree, which is now removed:

| Mutant | Tests that turn red |
|--|--|
| `seal` is a no-op | `an_engine_cannot_reopen_its_cache_link_for_writing` (`cache_seal.rs:322`, "the link opened read-write"). The five `cannot_write` tests stay green, as the code report says. |
| `seal` removed from `import_workbook` only | None of 115 (filters `cannot_reopen cannot_write workbook seal`), apart from T10's test that is already red (P2-1) |
| Startup seal removed from `remove_stray_partials` | None of 167 (filters `cache columnar seal partial stray evict`), apart from the same T10 test (P2-2) |

With the seal off, the read-write ATTACH and DELETE succeed despite the CSV the test plants at `<link>.wal`, so the red comes from the seal, not from the planted file.

## Check 7: the user's own `.duckdb` (L122)

Rated **P1, pre-existing, and broader than L122 says**. Details are under PRE-1. SQL that gets past the guard doesn't only plant a log: it can truncate the user's own database file in place, or rewrite it through a read-write re-attach, and the database lives outside the app's folders.

## Findings

### P1-1: two new tests set file times through a read-only handle, which Windows refuses (CI-blocking, not security)

- **Where:** `cache/columnar/tests.rs:327` (`a_published_cache_can_still_be_marked_as_used`) and `:351-354` (`a_published_cache_is_evicted_and_imported_again`), both `File::open(..).set_modified(..)` on a sealed cache.
- **Failure scenario:** on windows-latest, `File::open` asks for GENERIC_READ, and `set_modified` is `SetFileTime`, which requires a handle with FILE_WRITE_ATTRIBUTES (sdk-api `nf-fileapi-setfiletime.md`). Both tests panic with os error 5. `write(true)` can't work either, because the read-only attribute refuses write access. The core job goes red on Windows, and under L122 a red Windows run reopens T10a: it would reopen over a test bug and blur the `CreateHardLinkW` answer that run is waiting for.
- **Fix:** the repo already has the Windows-safe helper, `engines/tests.rs:138` `set_modified_time`. It asks for FILE_WRITE_ATTRIBUTES on Windows and `read(true)` elsewhere, and it is the skeleton's X12 fix (`docs/plans/2026-10-04-skeleton-exit-deviations.md:60`). Share it and use it in both tests.

### P2-1: nothing pins the workbook seal

- **Mutation:** with `seal(&partial)` gone from `import_workbook` (`workbook_import.rs:66`), no cache, seal or workbook test turns red, apart from T10's already-red one.
- **Failure scenario:** a later edit drops that line, so workbook caches publish as 0644. A workspace or join DETACHes its link and attaches the same inode read-write, writes, and checkpoints. Every node and workspace on that workbook then reads the planted rows, and every gate stays green.
- **Fix:** in `cache_breaches`, also try a read-write ATTACH of the link after the DETACH. The link's path is in `duckdb_databases()` before the DETACH. Each `cannot_write` test then pins the seal for its own engine kind and cache kind, workbook caches included.

### P2-2: nothing pins the startup seal

- **Mutation:** with the seal removed from `remove_stray_partials` (`columnar_files.rs:71-74`), no cache or columnar test turns red, apart from T10's already-red one.
- **Failure scenario:** every cache published before T10a is 0644 on an upgrading user's disk. If this seal regresses, each of those caches is writable through any engine's link, which brings back the L120 breach for all old caches, and the gates stay green.
- **Fix:** a test of about six lines: publish a cache, chmod it to 0644, start the worker, assert it is read-only. Probe 7 had that shape.

### P2-3: T10's red test pins a design T10a just removed

- **Where:** `workbook_attach.rs:56-66` (`workbook_node_reads_its_sheets_from_the_attached_cache`) requires the attached path to equal `<cache>/columnar/<key>.duckdb`.
- **Failure scenario:** under T10a every engine attaches a link in its spill folder. The T10 code worker can only make this test green by attaching the shared file, which is not allowed, or by changing the test, which is also not allowed. Attaching the shared file would bring back its `.wal`, though `workbook_node_cannot_write_…` would catch that.
- **Fix:** rule on it in T10's brief. The attached path should be a link to the cache (same device and inode), read-only, inside the node's own spill folder.

### P3 (no action needed for T10a)

- **P3-1: the Windows fallback in `files::remove_file` (`files.rs:40-58`) is redundant, and it is the only code that unseals a shared inode.** std 1.97.1 already deletes read-only files (see Check 4). The fallback runs only where std's POSIX delete is unavailable. There, a retry that succeeds removes the name and leaves the inode, still linked from engines' spill folders, unsealed, and it never re-seals it. Windows sharing stops a writer while any reader holds the file, so in practice no other engine reads what gets written. Suggest deleting the fallback and its wrapper, so the call sites go back to `fs::remove_file`: less code and no unseal window.
- **P3-2: `attach_alias` attaches whatever file sits at the link name** (`attach.rs:42-47`, the AlreadyExists arm). Probe 5: a workspace planted a database at `<spill>/<key2>.duckdb`, and the next lazy mount of source 2 read `planted`. Cache 2 and a fresh node were unaffected. This stays inside one engine, and SQL there can already redefine that engine's views. Optional: always replace the name, with `let _ = fs::remove_file(&link);` before `hard_link`, and drop the special case.
- **P3-3: the workbook node keeps its link after DETACH** (`mount/workbook.rs:62-71`). After lockdown it can read or re-attach its own cache through the link, which is its own data and nothing new. The link also pins an evicted cache's disk space until the node drops. Before T10a the node held no file. This is moot once T10 keeps the cache attached. If T10 is dropped, remove the link after the DETACH.
- **P3-4: stale text.** `engine.rs:61` (`caches`: "so its allow-list covers them"); `docs/plans/2026-10-02-rust-desktop-skeleton-design.md:134`. The threat model's SEC-5 section could also record T10a.
- **P3-5: no hard links means no cache.** On a file system without hard links (FAT32, exFAT, some network shares), every cached attach fails closed. The cache folder is the OS cache folder (APFS, NTFS, ext4), so this is an edge case. Noted only.

## Pre-existing, outside this diff: rulings needed

### PRE-1 (P1): attached databases. The user's own file can be wiped or rewritten. This is L122, rated.

- Attached `.duckdb` and `.db` sources are the user's own file, used in place (`features/sources/attach.rs:25-58`). The database node allows the file automatically, with its `.wal`, `.wal.checkpoint` and `.wal.recovery`. Workspaces (`mount.rs:96`) and joins (`joins.rs:133`) list the file and its `.wal`.
- **Probe 8:** `COPY (SELECT 'x' AS a) TO '<db>' (FORMAT csv, USE_TMP_FILE false)` from a database node, and again from a workspace, truncated the database to 4 bytes. A fresh database node then fails with "not a valid DuckDB database file".
- **Probe 3:** in a workspace, `DETACH` of the database, then a read-write `ATTACH '<db>'` and `INSERT … VALUES (666)`, all succeeded. The checkpoint on DETACH failed, because `.wal.checkpoint` isn't listed, and DuckDB reported a FATAL error. The row stayed in `<db>.wal`, and a fresh database node read `1 | 666`. The user's own DuckDB would fold it into the file on its next read-write open.
- The database node's read-write ATTACH comes back read-only, because of the instance's access mode. Its exposure is the truncation, plus planting files beside the database. Garbage logs were ignored by later opens in my probe.
- **Rating: P1, pre-existing.** Its reach is the same as L120's: the guard blocks every statement here. L122's "could plant a log" understates it.

### PRE-2 (P1): uploads can be rewritten in place

- A flat node lists its upload even while it reads the cache (`engine.rs:155`). A workspace lists every source file, `.xlsx` included (`mount.rs:98`). A join lists an uncached side's file (`joins.rs:156`).
- **Probe 1:** `COPY (SELECT 666 AS a) TO '<upload>' (FORMAT csv, HEADER true, USE_TMP_FILE false)` from a flat node turned `first.csv` into `a\n666\n`. A workspace over the same upload then read `666`. The default COPY was refused, because its `tmp_` file isn't listed. The next import re-keys on size and mtime, so it caches the tampered file.
- This is in neither L120 nor L122.

**The cause of both, and a direction for the ruling.** DuckDB's allowlist grants writes as well as reads, and `USE_TMP_FILE false` truncates any listed file in place. So no list may name a writable file that another engine reads.
- **Uploads:** T10a's pattern carries over cheaply, because uploads are the app's own copies. Seal them on arrival and at startup, and list an upload only while an engine scans it, as joins already do for cached sides.
- **Attached databases:** these can't be sealed. They are the user's file, and may be on another volume, which also rules out a hard link. They need a design decision, such as reading through a sealed snapshot in the cache.

## Gate

`docs/loop/gate.sh quick cannot_write cannot_reopen lockdown a_published_cache deleting_ cache_shared_with_another_source_survives_a_delete evicted_cache_is_imported_again import_matches_live_view node_engine_lists_sheets_as_tables eviction_removes_least_recent_over_cap two_workbook_nodes_on_one_key_read_one_cache join_engine cache_seal joins deleting_a_workbook_node leftover_partial_is_ignored mounting_touches_the_cache_file workspace_allow_list_is_exact`: **GATE PASSED**.
- fmt, clippy and architecture (11 tests) are green.
- Passing tests per filter: cannot_write 5, cannot_reopen 1, lockdown 20, a_published_cache 2, deleting_ 6, cache_shared… 1, evicted… 1, import_matches_live_view 1, node_engine_lists… 1, eviction_removes… 1, two_workbook_nodes… 1, join_engine 7, cache_seal 3, joins 17, deleting_a_workbook_node 3, leftover_partial_is_ignored 1, mounting_touches… 1, workspace_allow_list_is_exact 1.
- The library has 582 tests, so this was the main tree's build and not the probe build.

## Housekeeping

- **Scratch state:** the scratch worktree is removed (`git worktree list` is clean). The scratch files are deleted, and the temporary rustup target is removed.
- **Process note** (the T9 review's P3-3, which I hit): cargo hashes workspace members by their workspace-relative path, so a worktree build overwrote the main tree's test binary. The main tree then rebuilt it, because its dep-info named my probe file. Every later build of mine used a worktree-only feature (`--features review-probe`), which gives the mutants artifacts of their own. Future reviewers should do the same, not rely on touching files.
