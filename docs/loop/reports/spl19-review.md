# SPL-19 download review

Worker: `spl19-review`. Verdict: **fix**.

Reviewed the uncommitted diff and untracked implementation/tests on `rust-desktop/macos-backlog`, based on `0cbdc3a03d8a9e91655c3884ac009f26df7ec50f`. Read L30/L31, `CLAUDE.md`, and the tests/code reports. No production or test files were changed. CodeGraph reported no usable index; inspection continued directly from source.

## Ranked findings

### SPL19-R1 — P1 — Cleanup identifies ownership by a shared filename prefix

**Location:** `src-tauri/src/downloads.rs:65`, `src-tauri/src/downloads.rs:82`; `src-tauri/src/self_test.rs:19`.

**Failure scenario:** In a `QUARK_SELF_TEST=1` run, every successful download is offered to `remove_self_test_file`. A separate export named `quark-self-test-budget.csv` or `quark-self-testimony.json` is deleted too: both satisfy `starts_with("quark-self-test")`. Nothing associates cleanup with the particular blob created by `SCRIPT`. A download overlapping the test in an interactive self-test session can therefore lose its output. This is limited to self-test mode; normal launches do not invoke cleanup.

The predicate was checked without deleting files: both unrelated names above, the intended `quark-self-test.csv`, and its ` (1)` variant are selected. L31 authorizes cleanup of the test's own file, not every completed export sharing that prefix.

**Fix:** Give each test run an unguessable filename/identifier, bind the matching Requested URL and destination to that run, and consume that ownership record once on Finished. Delete only that recorded destination, including its actual collision suffix. Add negative cleanup tests for another successful export, a similar prefix, and an unregistered Finished event.

### SPL19-R2 — P2 — Finished discloses the absolute destination to page JavaScript

**Location:** `src-tauri/src/downloads.rs:55`, `src-tauri/src/downloads.rs:60`; `frontend/src/lib/downloads.ts:54`.

**Failure scenario:** An ordinary successful export calls the page global with a value such as `/Users/alice/Downloads/cars.csv`. Any page code receiving/intercepting the callback can read the account name and full directory. Applying `basename` later only changes the displayed message; it does not remove the disclosure. The implementation brief explicitly asks Rust to pass the file name. Keeping the tests' property name `path` does not require putting an absolute path in it.

**Fix:** Retain the complete `PathBuf` only in Rust for bookkeeping/cleanup. Serialize `path.file_name()` as a filename-only field, preserving the actual duplicate suffix; update the frontend contract and tests accordingly. Assert that the payload contains no parent directories for both a supplied Finished path and the Requested-path fallback.

### SPL19-R3 — P2 — Normal CI never executes the new Rust security tests

**Location:** `src-tauri/src/downloads/tests.rs:29`, `src-tauri/src/downloads/tests.rs:53`; integration point `.github/workflows/ci.yml:40` and `:56`.

**Failure scenario:** A subsequent change widens `allow_download` to additionally allow a foreign origin or another extension. The six new tests would reject that change when explicitly run, but normal push/PR CI runs only `cargo test -p quark-core`; these tests belong to package `quark`. Clippy compiles tests without executing their assertions. The bundle self-test runs only on main/manual workflows and exercises one allowed CSV, so even that positive path cannot detect widened policy. Thus the task's security regression remains able to pass CI.

**Fix:** Execute `cargo test -p quark --locked` in regular CI (or an explicitly scoped download test invocation) and verify a widened-policy mutation fails it. Preserve the bundled handler smoke test and document its main/manual scope. The local quick gate already executes these tests correctly.

### SPL19-R4 — P2 — Escape does not dismiss a completed JSON/workbook export

**Location:** `frontend/src/components/organisms/ExportMenu.svelte:74`, `frontend/src/components/organisms/ExportMenu.svelte:94`.

**Failure scenario:** Export JSON or an Excel workbook, then press Escape while the success row is visible. `saved` replaces the visible pane, but `pane` still equals `json` or `sheets`. `onDismiss` calls `backToRoot()` and returns without calling `onClose`; the saved row remains visible and trigger focus is not restored until a second Escape or the 2.4-second timer. This contradicts the new early-dismiss behavior described in `App.svelte:1432` and the code report.

An in-memory probe executed the actual `onDismiss` body with `saved` set and `pane='json'`: after Escape, `pane='root'`, `saved` remained set, and `onClose` had zero calls. The workbook takes the same branch.

**Fix:** Handle the saved-result state before the nested-pane Escape branch, calling `onClose` directly. Add component interaction coverage for Escape after both nested export formats and verify focus returns to the trigger.

## Gates and independent checks

| Check | Result |
| --- | --- |
| `export PATH="$HOME/.cargo/bin:$PATH"; docs/loop/gate.sh quick download_` | **PASS**, exit 0: fmt, workspace clippy, 11 architecture tests, all 6 download tests |
| `cd frontend && npm test && npm run check` | **PASS**, exit 0: 156 tests; Svelte check 0 errors, 0 warnings |
| Svelte autofixer analysis of `ExportMenu.svelte` and `App.svelte` | **PASS** for reported issues: both `issues: []`; suggestions concern existing effects/maps/sets |
| `git diff --check` | **PASS** |
| In-memory frontend helper probes | **PASS**: two concurrent same-name exports finish out of order by URL; the duplicate suffix is preserved; a null path uses the offered name; the shared global survives until the final waiter settles and is then deleted |
| Fallback/late-event probe with fake timers | **PASS**: resolves to L31's neutral message at 60 seconds; a late Finished does not settle or revoke again; global removed |
| Saved-state Escape probe | **REPRODUCED SPL19-R4** |
| Cleanup ownership predicate inspection/probe | **REPRODUCED broad selection in SPL19-R1**; no files were deleted |

## Remaining review observations and limits

- The current policy requires a blob URL, the existing exact app-origin check, and one of four extensions. No non-app-origin or disallowed-extension bypass was found in the current implementation. A hypothetical handler change returning true independently of `allow_download` is not exercised by the pure tests or the positive self-test; these are not behavioral handler tests.
- The six Rust tests only call `allow_download`; the frontend tests invoke a synthetic Finished callback. They do not exercise native destination bookkeeping, eval serialization, cleanup ownership, or UI interactions. The fallback test checks revocation but does not assert promise settlement/message; the independent probe verified the current implementation's L31 behavior. These checks should not be represented as native end-to-end coverage.
- The installed Wry 0.57.0 macOS implementation chooses the duplicate suffix before invoking Requested and supplies `None` on both success and failure completion. The new Rust map correctly retains that chosen destination and removes it by URL on Finished. This was verified from dependency source, not by a new native download run.
- `serde_json::json!` serializes data before direct `Webview::eval`. Quotes/control characters remain string data, and `</script>` does not terminate an HTML element because this path is direct evaluation, not HTML interpolation. No eval-injection construction was found. Unusual-name native execution was not run.
- The result stays in the existing Export organism and reuses its Icon atom, panel and transition styles. No duplicated component was added. The global reduced-motion rule suppresses the transition/animation duration. Success has `role="status"` and failure retains `role="alert"`; real screen-reader announcements and rendered focus behavior were not verified. SPL19-R4 is the independently reproduced interaction defect.
- No GUI/native self-test, packaged-origin run, full suite, or CI execution was performed by this reviewer. The earlier local self-test exit 0 is the implementation worker's evidence, not a fresh reviewer result. Only this report was written.

## Reviewed source fingerprints

```text
88468673050643ef62b0363a5793dbecadec2369860c4cd360aad9e81a8e4e84  src-tauri/src/downloads.rs
de4e28528962c517a6c357a21ad1ad1d54119de2d61949a138b9975333f073bf  src-tauri/src/self_test.rs
a89b2656078b9142254ed0b0facb24445ed61a3933a4fae402581e46ad902f88  src-tauri/src/lib.rs
8492913a2b402a746ddad0b0ba881acd8109dd8d89a001bf13ac364381a3d58f  frontend/src/lib/downloads.ts
2b016bc22cf3ed0de32fe890eb3338d7706aa162950298aabd113fe23bb20284  frontend/src/components/organisms/ExportMenu.svelte
68cc21ce45849019af36c119ff9d744a1c507dd2fd54fc69ac25a3e26ee9074e  frontend/src/App.svelte
```
