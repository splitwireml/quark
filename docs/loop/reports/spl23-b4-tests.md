# SPL-23 batch 4 (SEC-5, SEC-6): failing tests

Worker: spl23-b4-tests. Tests only; no production code changed. `cargo fmt --all --check` and
`cargo clippy -p quark-core --all-targets --locked -- -D warnings` are clean.

Files: `crates/quark-core/src/runtime/engine/tests.rs`, `crates/quark-core/src/runtime/dirs/tests.rs`.

## New tests

| Test | Item | Today |
|---|---|---|
| `flat_file_node_cannot_read_a_sibling_upload` | SEC-5: `read_text` on a sibling upload, and on `uploads/*`, is a Permission Error | FAIL |
| `workbook_node_cannot_read_other_uploads` | SEC-5: a workbook node reads no upload (CSV siblings, nor its own `.xlsx`); its sheet still reads | FAIL |
| `flat_file_node_spills_to_its_own_folder` | SEC-5: own `duckdb-tmp/<child>`, distinct from another node's, can't `read_text` the other's spill file, removed on drop, the other's folder survives | FAIL |
| `workbook_node_spills_to_its_own_folder` | SEC-5, workbook node | FAIL |
| `database_node_spills_to_its_own_folder` | SEC-5, `.duckdb` node | FAIL |
| `workspace_spills_to_its_own_folder` | SEC-5, workspace engine | FAIL |
| `two_engines_on_one_node_spill_apart` | SEC-5: two engines on the same node get different folders; dropping the old one leaves the new one's | FAIL (see ruling 1) |
| `every_engine_kind_has_extensions_and_configuration_locked` | SEC-6: flat file, workbook, database and workspace engines all have `autoinstall_known_extensions`, `autoload_known_extensions`, `allow_community_extensions` = false, and `SET memory_limit = '1GB'` fails | FAIL |
| `lockdown_locks_the_configuration` | SEC-6: after `lock_down_paths` and `lock_down_dirs` with `[]`: `SET memory_limit`, `SET threads`, `SET autoinstall_known_extensions` fail; `lock_configuration` = true | FAIL |
| `lockdown_caps_spilling_at_32_gib` | SEC-6, L33: `max_temp_directory_size` equals a connection's after `SET ... = '32GiB'` (`32.0 GiB`) | FAIL |
| `icu_parquet_and_json_are_statically_linked` | Guard: with autoload and autoinstall off and an empty `extension_directory`, icu/parquet/json are loaded and work | pass |
| `locked_nodes_still_read_parquet_json_and_time_zones` | Guard: locked parquet and JSON nodes read rows; ICU `timezone('Asia/Dubai', ...)` works on a locked node | pass |

The spill tests assert through `current_setting('temp_directory')` only: the folder is a direct child
of `Dirs::spill()`, exists while the engine lives, and is gone after `drop(engine)`. They don't pin the
folder's name format.

## Failure output (today)

```
lockdown_locks_the_configuration            panicked at dirs/tests.rs:119:9: paths   (SET memory_limit succeeded)
lockdown_caps_spilling_at_32_gib            left: "90% of available disk space"  right: "32.0 GiB"
flat_file_node_cannot_read_a_sibling_upload panicked: the sibling upload: the read succeeded with "secret\nsibling data\n"
workbook_node_cannot_read_other_uploads     panicked: a CSV upload: the read succeeded with "a\n1\n2\n"
*_spills_to_its_own_folder (x4), two_engines_on_one_node_spill_apart
                                            assertion `left != right` failed: the engine spills into the shared folder
                                            left == right == ".../cache/duckdb-tmp"
every_engine_kind_has_extensions_and_configuration_locked
                                            flat file: autoinstall_known_extensions  left: "true"  right: "false"
test result: FAILED. 14 passed; 10 failed (runtime::engine::tests + runtime::dirs::tests)
```

## Extensions: static or autoloaded

The workspace builds `duckdb` with `features = ["bundled", "parquet", "json", "icu", ...]`.

| Extension | Finding | Evidence |
|---|---|---|
| icu | **Statically linked** | `duckdb_extensions()`: loaded, `STATICALLY_LINKED`, `(BUILT-IN)`; loaded with autoload off and an empty extension folder |
| json | **Statically linked** | same as icu |
| parquet | **Statically linked** | loaded at open and with autoload off and an empty extension folder. But on this Mac `duckdb_extensions()` reports `install_mode = REPOSITORY`, path `~/.duckdb/extensions/v1.5.4/osx_arm64/parquet.duckdb_extension`: a stray install (likely from Python duckdb) overrides the reported mode. So the guard proves static linking functionally, not via `install_mode` |
| excel | **Not used.** Quark reads `.xlsx` with calamine into a DuckDB cache, never DuckDB's excel extension | Not built in. On this Mac it is *installed* in `~/.duckdb/extensions/v1.5.4` (not loaded), so with autoload on today a `read_xlsx(...)` call could autoload it from there. SEC-6's autoload-off closes that. Existing guard `importing_a_workbook_never_loads_the_excel_extension` stays green; the workbook node tests above cover xlsx reading |
| core_functions | Statically linked | `STATICALLY_LINKED` |

So turning autoload/autoinstall off removes nothing Quark relies on.

## Gate list

New (fail today, must pass):
```
flat_file_node_cannot_read_a_sibling_upload
workbook_node_cannot_read_other_uploads
flat_file_node_spills_to_its_own_folder
workbook_node_spills_to_its_own_folder
database_node_spills_to_its_own_folder
workspace_spills_to_its_own_folder
two_engines_on_one_node_spill_apart
every_engine_kind_has_extensions_and_configuration_locked
lockdown_locks_the_configuration
lockdown_caps_spilling_at_32_gib
```
Guards (green now, must stay green):
```
icu_parquet_and_json_are_statically_linked
locked_nodes_still_read_parquet_json_and_time_zones
the_import_connection_limits_duckdb_memory_to_one_gib
importing_a_workbook_never_loads_the_excel_extension
icu_is_loaded
session_zone_reads_offsetless_timestamptz
date_trunc_and_strftime_use_the_session_zone
default_zone
lockdown_cannot_be_undone
spill_folder_is_configured
the_import_connection_spills_under_the_cache_directory
node_datasets_per_format
```

## For the orchestrator

1. **Ruling: what "engine id" is.** If the spill folder is named by node id, an engine reopened while
   the old `Arc<Engine>` is still held shares the folder, and the old one's drop deletes it under the
   new one. `two_engines_on_one_node_spill_apart` demands a per-instance id (e.g. a UUID). Drop it from
   the gate if you rule node id is enough.
2. **Existing tests that pin the shared folder.** `spill_folder_is_configured` (dirs) asserts
   `configure_spill` sets `temp_directory` to `Dirs::spill()` itself, and
   `the_import_connection_spills_under_the_cache_directory` checks the import connection's spill. The
   code worker can't weaken them, so per-engine spill needs a new function beside `configure_spill`
   (or a ruling to change that test).
3. **Where the extension flags are set.** The threat model's test checks them on a raw connection after
   `lock_down_paths`; I test them on real engines instead, so the patch may use `Config::with` (as
   SEC-6 says) or `SET` in `lock_down`. Join engines (`runtime/joins.rs:76`), the export writer
   (`features/exports/copy.rs:35`, no spill configured) and the import connection aren't covered by
   these tests.
