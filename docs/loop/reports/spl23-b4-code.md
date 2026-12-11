# SPL-23 batch 4 (SEC-5, SEC-6): code

Worker: spl23-b4-code. All 10 red tests pass; no test weakened.

## Changes

- `runtime/dirs.rs`
  - `duckdb_config()`: `Config::default()` with `autoinstall_known_extensions`, `autoload_known_extensions`, `allow_community_extensions` = false (SEC-6, L59-3).
  - `configure_engine_spill(conn, dirs) -> EngineSpill`, beside the unchanged `configure_spill` (L59-2): creates `duckdb-tmp/<uuid v4>` (per instance, L59-1) and sets `temp_directory`. `EngineSpill` removes the folder on drop (warns, ignores NotFound). The guard is built before the `SET`, so a failed setup also cleans up.
  - `lock_down`: `SET max_temp_directory_size = '32GiB'` first (L33), then the allow-list, `enable_external_access = false`, and `SET lock_configuration = true` last.
- `runtime/engine.rs`: `Engine.spill: Option<EngineSpill>`, declared last so it drops after the connections. `open_node`:
  - flat file: `lock_down_paths` with the file plus, when a ready cache is attached, the cache file and its `.wal` (`database_paths`), as workspaces do;
  - `.duckdb`: unchanged lockdown, `duckdb_config()` + read-only, own spill.
- `runtime/mount/workbook.rs`: `open_node` returns `(Connection, EngineSpill)`; `lock_down_dirs(&conn, &[])` after `DETACH`.
- `runtime/mount.rs` (workspace), `runtime/joins.rs` (join engines): `duckdb_config()` + own spill. Join engines run user SQL, so they got per-engine spill too: on the shared folder DuckDB's implicit temp-dir allowance would let them read every engine's spill subfolder.
- `duckdb_config()` also on: export writer (`features/exports/copy.rs`), workbook import and columnar import (`Connection::open_with_flags`), `engine_version`.
- Export writer and columnar import already call `lock_down_*` and issue no `SET` after, so they are now config-locked for free (L59-3). The workbook import connection keeps the shared spill and no lockdown.

## Start-up sweep of crash leftovers

No new code: `AppState::load` already `remove_dir_all`s `duckdb-tmp` and recreates it (`runtime/state.rs` `empty_folder`, guarded by `spill_folder_is_emptied`). That removes every `duckdb-tmp/<uuid>` a crash leaves. Noted in `configure_engine_spill`'s doc.

## No `SET` after lockdown

`grep` of non-test code: the only `SET`s are `temp_directory` (dirs.rs), the lockdown ones, and `memory_limit` on the workbook import connection (never locked). Time zones are applied in Rust encoding (`shared/encode`), not via `SET TimeZone`. Cancellation uses `InterruptHandle`. Find's `ATTACH ':memory:'` after lockdown is not a `SET` and its tests pass.

## Test-file edits (no assertion changed)

- `runtime/engine/tests.rs` was 616 lines, over architecture's 400-line test cap (`test_files_stay_under_400_lines` failed). Moved the batch-4 block verbatim into `runtime/engine/tests/lockdown.rs` (`mod lockdown;`), with its imports.
- Added `use duckdb::Config;` there: `engine.rs` no longer imports `Config`, and `icu_parquet_and_json_are_statically_linked` used it through `use super::*`.

## Gate

- `docs/loop/gate.sh quick` with all 22 filters from the tests report (10 new + 12 guards): **GATE PASSED** (fmt, clippy `-D warnings`, architecture, every filter matched a passing test).
- `cargo test -p quark-core --locked`: all pass (lib 529 passed, every integration binary ok).
- Full gate (`gate.sh full`) not run: the orchestrator runs it.
