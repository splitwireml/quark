# SPL-24 T7 code: delete a workbook cache with its last node

Worker: `spl24-t7-code`.

## Change

- `runtime/sources.rs`: deletion resolves a workbook's key before falling back to the existing flat-file import key. The remaining-source check still runs after removing the node from the catalog; engines still drop before `remove_cache_files` runs.
- `runtime/catalog.rs`: `uses_cache` now recognizes workbook keys across all active sources, keeping a shared cache until its final node goes.
- `runtime/mount/workbook.rs`: extracted the existing `sheets_of`/`workbook_key` lookup from `allowed_paths` into `cache_key`, reused by deletion and the catalog. Allowed paths and engine attachment behavior are unchanged; no T10 work.
- Workbook caches use the existing `remove_cache_files` -> `remove_with_retry` path, including WAL removal and the Windows warning/eviction fallback.

## Tests and gates

Reproduced the tester's baseline with `cargo test -p quark-core --locked --lib runtime::sources::tests`: **9 passed, 4 failed**, exactly the four workbook cache assertions documented in the test report.

The first quick gate passed fmt/clippy but exposed the tester's `runtime/sources/tests.rs` at 485 lines, above the architecture cap of 400. Moved workbook fixture helpers and the existing oversized-workbook test into `runtime/sources/tests/workbook.rs`; all test assertions remain intact, and the four T7 test names remain unchanged. The oversized-workbook test now has the `runtime::sources::tests::workbook::` prefix. Files are now 396 and 95 lines. A subsequent fmt check caught a trailing blank line in the new helper file; removed it.

- **PASS:** `docs/loop/gate.sh quick runtime::sources::tests` (exit 0): fmt, workspace/all-target clippy, all 11 architecture tests, all 13 source lifecycle tests. Includes all four T7 tests and both existing CSV cache deletion tests.
- **PASS:** `cargo test -p quark-core --locked` (exit 0): 569 library tests passed, 1 ignored; dev-server, architecture, integration and doc-test targets completed without failures. Existing ignored performance tests remain ignored.
- **PASS:** `git diff --check`.

Commands used rustup first on PATH and `CARGO_INCREMENTAL=0`. No release builds, commits, branch changes, Linear calls or additional agents.

## Limits

Validated on this Mac. Windows was not run: the existing retry-and-leave-for-eviction behavior is preserved, as requested. The open-engine Unix test passes while the held workspace engine continues answering. Missing/unreadable source files remain subject to the existing best-effort key resolution and later cache eviction.
