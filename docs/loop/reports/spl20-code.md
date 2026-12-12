# SPL-20 code worker

PASS: implementation complete and all required validation passed.

Both backends now execute `SELECT count(*) FROM (<validated sql>)` for every requested XLSX sheet before writing any cells. More than 1,048,575 data rows returns 422 with the existing Rust wording, now identical in Python. Pure `sheet_fits` helpers accept the exact boundary. Rust preflights before creating its export file; Python preflights before constructing the write-only workbook, inside the existing exception cleanup for its empty temporary export file.

Rust retains the streaming row guard as a backstop because source data or volatile query results can change between preflight and writing. It uses the same error helper as preflight. No dependency, override, new connection, or structural refactor.

Added regressions in Rust and the shared Python suite: an oversized text cell on the first sheet and an over-limit second sheet must yield the row-limit error. This proves every sheet is counted before the first sheet is written. The four supplied tests remain intact (rustfmt only reformats one assertion).

Cancellation/lockdown audit: `xlsx.rs` runs its count through `service::read_to_end` (`service.rs:111`), which calls `Engine::read(None, work)` on that sheet's existing engine. `runtime/pool.rs:40` clones readers from the primary with its shared database, settings and lockdown. No unrestricted connection is opened. Query errors use existing `invalid_query` handling. Cancellation is an existing limitation: `runtime/cancel.rs:66` registers interrupt handles only for `Some(ticket)`; exports deliberately pass `None`. `exports/routes.rs:53` explicitly documents writing to completion even if the client leaves. The count inherits that intentional export policy; it does not become request-cancellable. Orchestrator notified. This is a static path audit, not a live disconnect test.

Actual branch: `suhaibathar/spl-20-xlsx-export-row-limit-python-parity-and`; the orchestrator confirmed this intentional per-issue stacked branch supersedes the stale branch named in worker rules. No branch switch, commit, push, Linear operation, or agent delegation.

## Validation

- PASS `docs/loop/gate.sh quick sheet_fits rows_are_counted`: fmt, workspace/all-targets Clippy, 11 architecture tests, one helper test and two count-first tests.
- PASS `uv run pytest -q tests/test_backend.py -k "sheet_fits or row_limit"`: 3 passed, 141 deselected, 0.58 s.
- PASS `cargo build -p quark-core --bin quark-dev-server --locked`: rebuilt the development server, 11.04 s.
- PASS `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py -k row_limit`: 2 passed, 142 deselected, 1.63 s. Includes the new later-sheet test.
- PASS `cargo test -p quark-core --locked`: 544 library unit tests and 50 tests across the other test targets; zero failures. Validation terminal exited 0.
- PASS `git diff --check`.

All cargo commands ran with rustup first on PATH and `CARGO_INCREMENTAL=0`. No release build. Boundary acceptance uses pure helper tests as required by L77; no million-row successful workbook was written.

## Changed files

Worker edits: `backend/app.py`, `crates/quark-core/src/features/exports/xlsx.rs`, `crates/quark-core/src/features/exports/xlsx/tests.rs`, `tests/test_backend.py`, this report. Both test files and production helper stubs were already dirty from the test worker; those changes were preserved.

Full `git status --short` after validation (includes pre-existing/orchestrator changes; `_rules.md` changed externally while this worker ran):

```text
 M backend/app.py
 M crates/quark-core/src/features/exports/xlsx.rs
 M crates/quark-core/src/features/exports/xlsx/tests.rs
 M docs/loop/briefs/_rules.md
 M docs/loop/ledger.md
 M docs/loop/workers-log.md
 M tests/test_backend.py
?? docs/loop/briefs/spl20-code.md
?? docs/loop/briefs/spl20-tests.md
?? docs/loop/reports/spl20-code.md
?? docs/loop/reports/spl20-tests.md
```
