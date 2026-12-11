# SPL-19 tests: failing tests for desktop downloads

Worker: spl19-tests. No commit. Production code is unchanged apart from two stubs and one `mod` line.

## Files

| File | What |
|---|---|
| `src-tauri/src/downloads.rs` | new: stub `allow_download`, `#[cfg(test)] mod tests;` |
| `src-tauri/src/downloads/tests.rs` | new: 6 Rust unit tests |
| `src-tauri/src/lib.rs` | `mod downloads;` added; `on_download` itself is untouched |
| `frontend/src/lib/downloads.ts` | new: stub `downloadBlob`, `REVOKE_FALLBACK_MS`, type `DownloadFinished`, and a real `clickAnchor` helper |
| `frontend/tests/downloads.test.js` | new: 6 node:test tests (the repo uses `node --test`, not vitest) |
| `frontend/package.json` | `tests/downloads.test.js` added to the `test` script's explicit list |

## Chosen signatures

Rust (`src-tauri/src/downloads.rs`):
```rust
pub(crate) fn allow_download(url: &str, file_name: &str, is_debug: bool) -> bool
```
`url` is `url.as_str()` from `DownloadEvent::Requested`. `file_name` is `destination.file_name()`. `is_debug` is `cfg!(debug_assertions)`. The function returns true only for a `blob:` URL whose inner origin passes `is_app_origin(url, is_debug)` and whose name ends in `.csv`, `.xlsx`, `.parquet` or `.json`. The stub keeps today's rule (`url.starts_with("blob:")`), so the tests for behaviour that already works pass and the tests for the bug fail. It is marked `cfg_attr(not(test), allow(dead_code, ...))`: the code step wires it into `on_download` and removes that attribute. `todo!()` was not used, because the workspace denies `clippy::todo`.

Frontend (`frontend/src/lib/downloads.ts`):
```ts
export type DownloadFinished = { url: string; path?: string | null; success: boolean };
export const REVOKE_FALLBACK_MS = 60_000;
export function downloadBlob(blob: Blob, filename: string,
  click?: (url: string, filename: string) => void): Promise<string>;
```
- The desktop app is detected by `globalThis.__QUARK_API__`, as in `api-transport.ts`.
- On the desktop, `downloadBlob` installs `globalThis.__quarkDownloadFinished(event: DownloadFinished)` (L30). The Rust `Finished` handler calls it through `Webview::eval` with `{ url, path, success }`.
- If the event's `url` matches, the URL is revoked and the promise settles: it resolves `Saved to Downloads/<basename(path) ?? filename>`, or rejects `Error('Could not save <filename>')`. Events for other URLs are ignored.
- If no event arrives within 60 s, the URL is revoked anyway.
- In the browser, the promise resolves `Downloaded <filename>` at once, and the URL is revoked after 60 s.
- `click` is injectable so the tests need no DOM. Its default, `clickAnchor`, is the anchor code from `App.svelte`.
- The promise's fate after the 60 s fallback (still pending, or rejected) is left open. The tests only pin the revoke. The orchestrator should decide this, because a promise that stays pending leaves `exporting` true.

## Test names and failure output

Rust: `cargo test -p quark -- download_`
```
test downloads::tests::download_allows_every_export_extension ... ok
test downloads::tests::download_allows_app_origin_blobs ... ok
test downloads::tests::download_refuses_http_and_data_urls ... ok
test downloads::tests::download_allows_the_dev_server_only_in_debug ... FAILED
  assertion failed: !allow_download(url, "cars.csv", false)
test downloads::tests::download_refuses_blobs_from_other_origins ... FAILED
  blob:https://example.com/6f1c2a9e
test downloads::tests::download_refuses_other_extensions ... FAILED
  "run.sh"
test result: FAILED. 3 passed; 3 failed
```
The 3 passing tests pin behaviour that exists today, so the fix cannot break it. The 3 failing tests are the bug: other-origin blobs, release builds accepting the dev origin, and extensions. `cargo fmt --check` and `cargo clippy -p quark --all-targets -D warnings` are clean. `download_` matches no other test in the workspace.

Frontend: `cd frontend && node --experimental-strip-types --test tests/downloads.test.js`. All 6 fail: the stub rejects, or `__quarkDownloadFinished is not a function`.
- `download_desktop_success_says_saved_to_downloads`
- `download_desktop_success_without_path_uses_offered_name`
- `download_desktop_failure_rejects_with_error`
- `download_browser_says_downloaded_at_once`
- `download_desktop_revokes_only_on_its_finished_event`: fake timers. No revoke at 59 999 ms or on another URL's event; one revoke on its own event; none again later.
- `download_desktop_revokes_after_fallback_without_finished`: fake timers. Revoked at exactly 60 000 ms.

`npm run check` reports 0 errors and 0 warnings.

## Handler-installed check: not cheap, so not built

`open_window` builds a real `WebviewWindowBuilder` on `&App` (Wry). The builder exposes no getter for its handlers. Checking it would mean making `open_window` generic over `Runtime` and adding tauri's `test` feature (mock runtime), or a source-text grep of `lib.rs`, which is brittle. Instead, the self-test below fails when `.on_download(...)` is removed: no `Finished` event arrives, so the run times out and exits 1.

## Self-test plan (described, not built)

1. Add to `SCRIPT` in `self_test.rs`, after the two API calls:
   - define `window.__quarkDownloadFinished = (e) => { if (e.url === url && e.success) fetch(`${base}/api/self-test`, { method: 'POST', headers }); }`;
   - create `url = URL.createObjectURL(new Blob(['quark,self-test\n'], { type: 'text/csv' }))`;
   - click an anchor with `download = 'quark-self-test.csv'`.
   - Move the existing `POST /api/self-test` into that callback, so the run passes only after the API round trip and a successful blob download.
2. The path is the real one: `on_download` → `allow_download` (an app-origin blob with `.csv`) → WebKit saves to Downloads → `Finished { success: true }` → `Webview::eval` of the L30 global → the page POSTs → `watch` exits 0. Any break (handler removed, origin check too narrow, eval missing, `success: false`) ends in the 30 s timeout and exit 1.
3. The test removes its own file: in the `Finished` branch, when self-test is on, `std::fs::remove_file(path)`. Otherwise every CI run, or local run, leaves `quark-self-test*.csv` in `~/Downloads`. Self-test state can reach the handler through `app.manage(SelfTest)` and `webview.try_state::<SelfTest>()`.
4. CI: no change is needed. The `bundle` job already runs the built app with `QUARK_SELF_TEST=1` (`.github/workflows/ci.yml`, step "Self-test the built app"). The page origin there is `tauri://localhost` (macOS) or `http://tauri.localhost` (Windows), and both are allowed.

**Locally on this Mac:** `QUARK_SELF_TEST=1 cargo run -p quark` builds a debug binary without `custom-protocol`, so it loads `devUrl` `http://localhost:5173`. It needs `cd frontend && npm run dev` running first, and then the blob origin is `http://localhost:5173`, which `allow_download` accepts only in debug. It should work that way. I did not run it, because it opens a GUI window and writes to `~/Downloads`. To test the packaged origin locally, run `npx @tauri-apps/cli build`, then `QUARK_SELF_TEST=1 QUARK_DATA_DIR=$(mktemp -d) target/release/bundle/macos/Quark.app/Contents/MacOS/quark`.

## Gate list

```
docs/loop/gate.sh quick download_allows_app_origin_blobs download_allows_every_export_extension download_refuses_blobs_from_other_origins download_refuses_http_and_data_urls download_refuses_other_extensions download_allows_the_dev_server_only_in_debug
cd frontend && npm test
```
