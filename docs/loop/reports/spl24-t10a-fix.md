# SPL-24 T10a fix: review findings (L123)

Worker: spl24-t10a-fix. Made exactly the six fixes L123 lists. T10 and T10b are untouched.

## Changes

- **P1-1.** `set_modified_time` moved from `engines/tests.rs` to `state/fixtures.rs` as `pub(crate)`, verbatim. `mounting_touches_the_cache_file` keeps using it through `fixtures::*`. `a_published_cache_can_still_be_marked_as_used` and `a_published_cache_is_evicted_and_imported_again` now call it instead of `File::open(..).set_modified(..)`. That gives them FILE_WRITE_ATTRIBUTES on Windows and `read(true)` elsewhere. There is one copy.
- **P2-1.** In `cache_breaches` (`engine/tests/cache_seal.rs`), the path `own` is attached from is read from `duckdb_databases()` before the DETACH. After the DETACH, `ATTACH <link> AS rw_link` and `DELETE FROM rw_link.main.<sheet>; CHECKPOINT rw_link` must each be refused. The workbook node has nothing attached, so it skips this check, as before. T10 attaches its cache, and this check then covers it automatically.
- **P2-2.** New test `startup_seals_a_cache_published_before_the_seal` in `engine/tests/cache_seal.rs`. It publishes through the real worker, clears the read-only flag, starts and shuts down a `ColumnarWorker`, then asserts the cache is read-only again. I put it in `cache_seal.rs`, not `columnar/tests.rs`, because the latter would have reached 407 lines, over the architecture test's 400-line cap. Note: on Unix, `set_readonly(false)` makes the file world-writable (0666), not 0644. Both modes are writable, so the test is the same. The clippy allow is scoped to the test and explained there.
- **P3-1.** Deleted the Windows clear-and-retry `files::remove_file`. `remove_with_retry`, `remove_partial` and `evict` call `std::fs::remove_file` again. No wrapper is left, because the old one did no logging, and every call site already logs on its own. The reason: std ≥1.86 (rust-lang/rust#134679) already deletes read-only files on Windows, and we pin 1.97.1. So the fallback was dead code on supported systems. Where it did run, it unsealed an inode that other engines' links still share, and never sealed it again. A one-line comment at `remove_with_retry` records why no unseal is needed.
- **P3-2.** `attach_alias` now runs `let _ = fs::remove_file(&link)` before `fs::hard_link`, and the AlreadyExists arm is gone, along with `use std::io`. A file planted at the link name is replaced by a link to the real cache. A repeated attach of the same key re-links the same inode, and `ATTACH IF NOT EXISTS` stays a no-op. On Unix, unlinking a name an engine has attached is harmless. On Windows, DuckDB opens files with FILE_SHARE_DELETE, so the delete is allowed.
- **P3-4.**
  - `engine.rs` `caches` doc: the allow-list now names no cache. Each mount attaches a link in the engine's own spill folder.
  - `docs/plans/2026-10-02-rust-desktop-skeleton-design.md` §5.4: workspaces no longer allow cache files. Caches are sealed and attached through a link (T10a).
  - `docs/security/threat-model.md` SEC-5: one paragraph added on T10a.

## Mutations (each restored, and verified restored by grep and a green rerun)

| Mutant | Result |
|--|--|
| `seal(&partial)` in `import_workbook` replaced by `Ok(())` | `workspace_cannot_write_an_attached_workbook_cache` **red**: "the link after DETACH: `ATTACH '…/duckdb-tmp/<uuid>/<key>.duckdb' AS rw_link` succeeded" and "a write through the link: `DELETE FROM rw_link.main."Sales"; CHECKPOINT rw_link` succeeded" (4 breaches). The other five `cannot_write`/`cannot_reopen` tests stayed green, as expected: their caches come from the flat importer, which is still sealed. |
| Startup `seal(&path)` in `remove_stray_partials` replaced by `Ok(())` | `startup_seals_a_cache_published_before_the_seal` **red** (assert at `cache_seal.rs:372`). I ran this after moving the test to its final file. |

## Gate

- `docs/loop/gate.sh quick cannot_write cannot_reopen lockdown a_published_cache deleting_ cache_shared_with_another_source_survives_a_delete evicted_cache_is_imported_again import_matches_live_view node_engine_lists_sheets_as_tables eviction_removes_least_recent_over_cap two_workbook_nodes_on_one_key_read_one_cache join_engine cache_seal joins deleting_a_workbook_node leftover_partial_is_ignored mounting_touches_the_cache_file workspace_allow_list_is_exact startup_seals`: **GATE PASSED**. That is the code report's line plus `startup_seals`, and it covers fmt, clippy `-D warnings` and architecture.
- `cargo test -p quark-core --locked --no-fail-fast`:
  - lib: 581 passed, 1 failed, 1 ignored.
  - integration: everything else is green.
  - The only reds are T10's two: `workbook_node_reads_its_sheets_from_the_attached_cache` (lib) and `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb` (`tests/workbook_node_footprint.rs`).

## Files

`runtime/files.rs`, `runtime/cache/columnar_files.rs`, `runtime/mount/attach.rs`, `runtime/engine.rs` (comment), `runtime/state/fixtures.rs`, `runtime/engines/tests.rs`, `runtime/cache/columnar/tests.rs`, `runtime/engine/tests/cache_seal.rs`, `docs/plans/2026-10-02-rust-desktop-skeleton-design.md`, `docs/security/threat-model.md`. No scratch files left.
