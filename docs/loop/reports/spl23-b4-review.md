# SPL-23 batch 4 (SEC-5, SEC-6): review

Worker: spl23-b4-review. Scope: the uncommitted diff minus `docs/loop`, against SEC-5, SEC-6, L33 and L59.
I probed a debug `quark-dev-server` built from this diff (port 18765, scratch data folder), and DuckDB
1.5.4 directly (the venv's Python `duckdb` 1.5.4, the same engine as `duckdb-rs` 1.10504).

**Verdict: `ship`.** There are no P0 or P1 findings. The three P2 findings below are follow-ups and
don't block this batch.

## Findings

### P2-1. `lock_configuration` does not freeze some PRAGMAs and client-only SETs (upstream)

After `lock_down`, on the primary connection and on a `cursor()` clone (the same as a `ReaderPool` reader), these
statements still succeed:
- `PRAGMA enable_verification`, `verify_parallelism`, `verify_external`;
- `PRAGMA disable_optimizer`, `enable_object_cache`;
- `PRAGMA enable_profiling` (with no argument), `enable_progress_bar`, `enable_print_progress_bar`;
- `PRAGMA force_checkpoint`, `disable_checkpoint_on_shutdown`;
- `SET search_path`, `SET schema`, `SET variable x = 1`.

These still fail as they should:
- every real option, through `SET`, `SET SESSION`/`GLOBAL`, `PRAGMA x=…` or `RESET x`;
- `PRAGMA enable_profiling='json'` and `profiling_output`, so no profile file is written.

So the brief's "no `SET` works, including through `PRAGMA`" is only partly true. This is a DuckDB
limitation: these PRAGMAs write the client config directly, without going through the lock.

- **Failure scenario.** A future route runs user SQL without `check_select`, which is SEC-6's own premise.
  `PRAGMA enable_verification` on a pooled reader makes every later query on that reader run its verification variants, multiplying the CPU cost.
  `PRAGMA enable_profiling` prints query plans, with their literals, to the process's stdout.
  Today `check_select` refuses all of these with a 422, so none of them can be reached.
- **Fix.** Add one line to SEC-6 in the threat model or the ledger naming this residual. Optionally, add a guard test that
  pins the set, so a DuckDB upgrade that changes it gets noticed. No code change is needed for this batch.

### P2-2. A result build's cloned connection can outlive its engine's spill folder

`Engine.spill`'s comment says "last, so it goes after the connections close". But `cache/result_build.rs:101`
runs a `try_clone()` on its own thread, and that clone can outlive the `Engine` when a node is deleted or reopened during a build.

- **Failure scenario.** A big ordered result build spills, then the node is reopened, so `EngineSpill` drops and removes the folder.
  The build's next spill fails with `IO Error: Cannot open file ".../duckdb_temp_storage_*.tmp": No such file or directory`.
  I reproduced this on DuckDB 1.5.4, and the build is marked Failed.
  If the build had not spilled yet, DuckDB recreates the folder itself and removes it when the clone closes.
  Either way nothing a user sees breaks: that engine's result cache is unreachable once the engine is gone.
- **Fix.** Correct the comment ("after the engine's own connections close; a result build's clone may outlive it").
  Alternatively, give the build thread an `Arc` of the spill guard. This is optional.

### P2-3. The workbook import connection has no spill cap

`import_connection` (`cache/workbook_import.rs:65`) keeps the shared folder and does no lockdown, as L59 allows.
As a result it also never gets L33's 32 GiB `max_temp_directory_size`, and stays at DuckDB's "90% of available disk space".

- **Failure scenario.** A workbook that spills heavily on import, with the memory limit at 1 GiB, could fill the disk.
  The N1/L55 budgets (1 GiB of inflation, a cap on staged cell text) make that unlikely.
- **Fix.** Add one `SET max_temp_directory_size = '32GiB'` next to its `SET memory_limit`. This is cheap and needs no lock.

### Note (pre-existing, outside this batch)

The export writer (`features/exports/copy.rs`) configures no spill folder. DuckDB's in-memory default is
`temp_directory = '.tmp'`, relative to the process's working folder. The writer now has the 32 GiB cap and the
extension flags. The tests worker already noted this, and it is not new.

## Probe results

### 1. SEC-5

Six live engines took part: a CSV node, a Parquet node, a workbook node, a `.duckdb` node, the default workspace, and a join (CSV ⨝ duckdb).

On each engine I ran these probes, each taken from a reader with a different node's id:
- `read_text`, `read_blob` and `glob` on a sibling upload and on `uploads/*`;
- `read_csv('uploads/*.csv')` and `read_parquet('uploads/*.parquet')`;
- `glob` and `read_blob` on `duckdb-tmp/*`, on `duckdb-tmp/**`, on `duckdb-tmp/*/*` and on another engine's spill folder;
- `glob('cache/**')`, plus `read_blob` and `glob` on `cache/columnar/*`;
- the original `.xlsx` and `.duckdb` files, `/etc/hosts`, and `read_json_auto('http://…')`.

Results:
- **Nodes and the join.** Every probe got a 422 Permission Error, except reading the engine's own `.duckdb` source.
- **Workspace.** It reads its own sources, which here are both CSVs and the workbook upload in the same project, and its own spill folder (empty). Every other path is refused.
- **Allow-lists.**
  - Flat-file nodes allow exactly the file, plus the cache file and its `.wal`. DuckDB adds `.wal.recovery` and `.wal.checkpoint` itself.
  - The workbook node has `allowed_paths = []` and `allowed_directories = [own duckdb-tmp/<uuid>/]`.
  - Every engine has its own `duckdb-tmp/<uuid>`. All six were distinct.
- **Normal flows.** These all returned 200 with the right rows:
  - node queries, the workbook sheet, the duckdb table, the join query and all 5 workspace views;
  - the CSV export, and the two-node XLSX export.
  - The whole UI suite also passed (see 4).

### 2. SEC-6

- **Extension flags.** All six live engines report `lock_configuration = true`, the autoinstall, autoload and community flags all false, and `max_temp_directory_size = 32.0 GiB`.
- **Openers.** I checked every connection opener in the diff:
  - `engine.rs`, both arms;
  - `workbook.rs`, `mount.rs` (the workspace and `engine_version`) and `joins.rs`;
  - `copy.rs`, `columnar.rs` and `workbook_import.rs`.
  All of them use `duckdb_config()`, and `grep` finds no `Connection::open*` without it.
- **Locked options.** After the lock, `SET`, `SET SESSION`/`GLOBAL`, `PRAGMA x=…` and `RESET x` all fail on the primary and on clones.
  That covers `lock_configuration` itself, `max_temp_directory_size`, `memory_limit`, `threads`, `TimeZone`, `autoinstall_known_extensions` and `custom_extension_repository`.
  `RESET ALL` is not implemented.
  The exceptions are in P2-1.
- **INSTALL and LOAD.**
  - `INSTALL x` and `INSTALL x FROM 'http://…'` fail with a Permission Error on the extension folder.
  - `FORCE INSTALL` fails the same way.
  - `LOAD x`, `LOAD '/path'` and `LOAD 'http://…'` fail with "Loading external extensions is disabled".
  - `read_xlsx` is a Catalog Error: the extension is not autoloaded.
- **`SET` after lockdown.** The only non-test `SET`s are:
  - `temp_directory` (in setup);
  - the lockdown's own statements;
  - `memory_limit` on the never-locked import.

  Time zones are applied in Rust (`shared/encode`), cancellation uses `InterruptHandle`, and there is no profiling or progress-bar `SET`.
  `ATTACH ':memory:'` (Find and result builds) still works after the lock. The other `ATTACH`es run before the lock, or on a workspace's allow-listed files.
- **Spill cap.** It holds: `SET max_temp_directory_size='1TB'` after the lock fails.

### 3. Spill lifecycle

- **Delete.** Deleting the CSV, workbook and `.duckdb` nodes each removed that node's folder. Deleting the CSV also dropped the workspace engine and removed its folder.
  The next workspace query reopened it with a new UUID, and the old folder stayed gone.
- **Join engine.** It and its folder outlive the deletion of its left source; join engines are reaped elsewhere.
  This was already so before this batch, and the folder goes with the engine.
- **Panic and cancel.** Neither drops the engine (`Arc`, with poison recovery), so the folder stays while the engine lives, as it should.
  A panic during open unwinds, and the guard drops with it. A failed open drops `EngineSpill` on the `?` path.
  `EngineSpill` is built before the `SET`, so a failed `SET` also cleans up.
- **Field order.** Fields drop in declaration order (`primary`, `pool`, …, `spill` last), so the engine's own connections close first (but see P2-2).
- **Crash.** After `kill -9`, the 3 live `duckdb-tmp/<uuid>` folders stay on disk. On the next start `AppState::load` runs `empty_folder(duckdb-tmp)` and recreates it.
  The folder was empty after the restart, so a crash leaks the folders only until the next launch.

### 4. Regressions

- **Opening a node.** The added work is one UUID, one `mkdir`, 2 extra `SET`s, 3 config flags, and an `rmdir` on drop.
  Micro-benchmarked on DuckDB 1.5.4 (median of 200): a connection's setup takes 2.90 ms before and 3.07 ms after, so +0.17 ms per open.
  On the live debug server, the first query on a node had a median of 1.9 ms and a warm query 1.6 ms. Opening a node costs no noticeable extra time.
- **`docs/loop/gate.sh full`: GATE PASSED.**
  - Rust: fmt and clippy are clean, `quark-core` lib has 529 passing, all integration binaries are ok, and the tauri tests have 15 passing.
  - pytest: 160 passed and 20 skipped against Rust; 176 passed and 4 skipped against Python.
  - Frontend: 156 passing and 0 failing; check and build are ok.
  - Live job: 14 ok.

## Diff notes (no finding)

- Moving the batch-4 tests into `runtime/engine/tests/lockdown.rs` is verbatim apart from imports. It keeps the 400-line cap.
- `duckdb_config()` is `pub` while `EngineSpill` and `configure_engine_spill` are `pub(crate)`. The export and cache modules use it, so `pub(crate)` would be enough. This is a nit.
