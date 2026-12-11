# SPL-19 fix round 1

Worker: `spl19-fix1`. All four findings **fixed**. No commit.

## Findings

| Finding | Status | Change and evidence |
|---|---|---|
| R1 (P1): cleanup ownership | **FIXED** | Each self-test gets a separate 32-byte OS-random identifier via the existing `generate_token`, encoded in its offered filename. The handler recognizes that exact name or its numeric native collision suffix once on Requested, binds the URL to the actual destination and ownership flag, and consumes the record on Finished. Cleanup deletes only that recorded destination on success, never a path nominated by Finished. |
| R2 (P2): path disclosure | **FIXED** | Rust retains full paths. Finished serializes `{ url, filename, success }`, with `filename` derived from `Path::file_name()` after supplied-path / Requested fallback selection. Frontend contract and fixtures use `filename`, preserving collision suffixes; the basename workaround was removed. The Rust payload test asserts exact fields, no `path` field, no directory separators in the filename, and no parent directory in serialized JSON for both paths. |
| R3 (P2): CI coverage | **FIXED** | Added `cargo test -p quark --locked` to the ordinary `core` matrix job (macOS, Windows, Ubuntu). That job already builds the frontend and installs the Linux native packages. The bundled handler self-test is preserved; the `bundle` job still runs only on main or manual workflow dispatch. Widened-policy mutation fails the exact added command; see below. |
| R4 (P2): saved Escape | **FIXED** | `ExportMenu.onDismiss` handles `saved` before the nested-pane branch and calls the existing `onClose`, which restores trigger focus in App. New `frontend/tests/live/downloads-browser.mjs` drives the real App against the Rust core for CSV, Parquet, JSON and XLSX. It pauses the automatic close timer, moves focus onto the result, presses Escape once, then asserts the panel is detached and the Export trigger is focused. |

Rust cleanup tests create actual files in an isolated temporary directory and verify: another successful export survives; shared/similar prefixes survive; unregistered Finished and wrong-URL Finished events cannot delete a file; collision-suffixed ownership cleans only the Requested destination even when Finished supplies another path; duplicate Finished and a second Requested cannot reclaim the run; failure consumes ownership without deleting. Fixture directories are removed on drop. Existing six policy tests were preserved.

## Mutation and interaction evidence

Temporarily changed only the extension predicate from `has_export_extension` to `(has_export_extension || file_name.ends_with(".sh"))`, then ran the CI command:

```text
$ cargo test -p quark --locked
exit 101
---- downloads::tests::download_refuses_other_extensions stdout ----
thread ... panicked at src-tauri/src/downloads/tests.rs:98:9:
"run.sh"
test result: FAILED. 11 passed; 1 failed
```

Reverted that exact mutation, asserting the restored file bytes equal the pre-mutation snapshot. Final required quick gate and package tests pass with the original four-extension policy.

Before the Escape fix, the new browser test passed CSV and Parquet, then failed on JSON after one Escape:

```text
ok download_saved_csv_escape_restores_trigger_focus
ok download_saved_parquet_escape_restores_trigger_focus
locator.waitFor: Timeout 10000ms exceeded.
waiting for getByRole('group', { name: 'Export', exact: true }) to be detached
```

After the fix, the same browser test exits 0:

```text
ok download_saved_csv_escape_restores_trigger_focus
ok download_saved_parquet_escape_restores_trigger_focus
ok download_saved_json_escape_restores_trigger_focus
ok download_saved_xlsx_escape_restores_trigger_focus
```

Command: `cd frontend && PLAYWRIGHT_MODULE=/tmp/spl19-pw/node_modules/playwright/index.mjs QUARK_LIVE_BROWSER=chromium node tests/live/downloads-browser.mjs`. Playwright 1.58.2 was installed only under `/tmp/spl19-pw`; no project dependency or lockfile changed. The existing live harness discovers the new `*-browser.mjs` file in CI. This locally exercises Chromium with reduced motion; WebKit/other platforms were not run locally.

## Required gate tails

All Rust commands used rustup first: `export PATH="$HOME/.cargo/bin:$PATH"`.

`docs/loop/gate.sh quick download_` — **PASS**, exit 0:

```text
== fmt
== clippy
Finished `dev` profile
== architecture
11 passed; 0 failed
== test download_
12 passed; 0 failed
== GATE PASSED
```

`cargo test -p quark --locked` after restoring the mutation — **PASS**, exit 0:

```text
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
src/main.rs: 0 passed; 0 failed
Doc-tests quark: 0 passed; 0 failed
```

`cd frontend && npm test && npm run check && npm run build` — **PASS**, exit 0:

```text
# tests 156
# pass 156
# fail 0
svelte-check found 0 errors and 0 warnings
vite: 450 modules transformed; built in 1.70s
```

Build retains the existing >500 kB chunk warning. Svelte autofixer on ExportMenu reports `issues: []`; suggestions concern its existing effects/measurements. `git diff --check` passes.

## Local native self-test

Started `npm run dev -- --host localhost --strictPort` on :5173, then ran `QUARK_SELF_TEST=1 QUARK_DATA_DIR=<isolated temp directory> cargo run -p quark` with rustup first. **PASS**, exit 0. App log:

```text
INFO quark::downloads: saving a download destination=/Users/mali/Downloads/quark-self-test-ba350c78f347e4edf6ce62fd41f1d1eee56f1c94886f13e3e5c0d819ca2b9c3d.csv
INFO quark::self_test: transport self-test finished is_passed=true
```

Downloaded self-test files before: 0; after: 0; new self-test files left: none. The app test data directory was removed and the worker's Vite server stopped. Native collision cleanup and unrelated-file survival are covered by the Rust filesystem tests, not additional native GUI downloads.

## Scope and limits

Changed only `.github/workflows/ci.yml`, `src-tauri/src/{downloads.rs,downloads/tests.rs,self_test.rs,lib.rs}`, `frontend/src/lib/downloads.ts`, `frontend/src/components/organisms/ExportMenu.svelte`, `frontend/tests/{downloads.test.js,live/downloads-browser.mjs}`, and this report. Preserved the pre-existing worktree changes, including the parent-owned ledger and worker log. CodeGraph reported no usable index; source inspection was used without indexing. No agents were started; `hc` children ran only commands/servers.

No full suite, packaged-origin app, remote CI execution, or Windows/Linux native run. The native smoke test verifies this local macOS debug/dev-origin path. The new core-matrix command and existing main/manual bundle smoke remain configured CI checks, not observed remote results.
