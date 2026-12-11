# SPL-19 code: desktop downloads

Worker: spl19-code. No commit.

## Changes

| File | What |
|---|---|
| `src-tauri/src/downloads.rs` | `allow_download`: a `blob:` URL, `is_app_origin(url, is_debug)`, and a `Path::extension` in `csv`/`xlsx`/`parquet`/`json`. New `handler(is_self_test)` replaces `lib.rs`'s `on_download`. |
| `src-tauri/src/lib.rs` | `on_download` removed; `.on_download(downloads::handler(is_self_test))`; unused imports dropped. |
| `src-tauri/src/self_test.rs` | `SCRIPT` adds the blob download; `FILE_STEM` const. |
| `frontend/src/lib/downloads.ts` | `downloadBlob` implemented. |
| `frontend/src/components/organisms/ExportMenu.svelte` | new `saved` prop and a result pane. |
| `frontend/src/App.svelte` | `runExport` uses `downloadBlob`, keeps the panel open with the result, then closes it. |

### Rust handler
- **Requested:** `allow_download(url, destination.file_name(), cfg!(debug_assertions))`. Allowed: log, and remember `url -> destination`. Refused: warn with url and file name.
- **Finished:** `path.or(remembered destination)`, because **wry on macOS always passes `path: None`** (wry 0.57 `download_did_finish`). The destination from Requested is the final one: wry uniquifies `name (1).ext` before calling the handler. Keeps the `success: false` error log. Then `webview.eval("window.__quarkDownloadFinished?.(<serde_json {url, path, success}>);")`, logging an eval error.
- `path` is the full path, matching the tests report's `DownloadFinished` type; the page takes its basename. (The brief said "the file name": the page shows only the name, but the key stays `path` so the frontend contract and tests are unchanged.)
- **Self-test cleanup:** when `is_self_test && success`, removes the saved file, and only if its name starts with `quark-self-test`. The flag comes in by closure from `open_window`, so no `app.manage` is needed.

### Frontend `downloadBlob`
- **Browser** (no `__QUARK_API__`): click, revoke after 60 s, resolve `Downloaded <name>` at once.
- **Desktop:** a module-level `Map<url, settle>`; `__quarkDownloadFinished` is set to one shared `dispatch`, so concurrent exports don't clobber each other. On its own event: clear the fallback, revoke, resolve `Saved to Downloads/<basename(path) ?? name>` or reject `Could not save <name>`. On the 60 s fallback: revoke and resolve `Download started: <name>` (L31). The global is deleted when nothing waits and it is still ours.

## UI behaviour
- The clicked format (CSV, Parquet, a JSON shape, or the workbook's Export button) answers in place. The panel stays open, its frame morphs down to one result row (download icon, accent colour, `role="status"`): "Saved to Downloads/cars.csv", "Downloaded cars.csv" or "Download started: cars.csv".
- **Transition:** the existing panel height morph (260 ms, `cubic-bezier(0.32,0.72,0,1)`) plus the pane slide-in (220 ms). No new keyframes. **Reduced motion:** the global `app.css` `prefers-reduced-motion: reduce` rule cuts every animation and transition to 0.001 ms, so the row just appears.
- **Failure:** the panel stays on its formats with the existing `role="alert"` error line ("Could not save cars.csv").
- **Return to normal:** a 2.4 s timeout (`EXPORT_SAVED_MS`) closes the panel and returns focus to the Export trigger. Escape or a click outside closes it sooner, through the existing `dismissable`. The timer is cleared in `closeExport`, so it can't close a panel reopened later.
- The DatasetHead trigger shows "Exporting…" until the result arrives (60 s at most, by L31).

## Self-test
Run locally: `npm run dev` (Vite on :5173), then `QUARK_SELF_TEST=1 QUARK_DATA_DIR=$(mktemp -d) cargo run -p quark`. **Exited 0.** From the app log:
```
INFO quark::downloads: saving a download destination=/Users/mali/Downloads/quark-self-test.csv
INFO quark::self_test: transport self-test finished is_passed=true
```
`~/Downloads` holds no `quark-self-test*` afterwards, so the cleanup works. The dev origin `http://localhost:5173` passed `allow_download` (debug build). The packaged origin (`tauri://localhost`) was not run locally; CI's bundle job covers it.

## Gate tails
`docs/loop/gate.sh quick download_`:
```
== GATE PASSED
```
`cd frontend && npm test && npm run check && npm run build`:
```
# pass 156
# fail 0
COMPLETED 476 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS
vite build: ok (only the existing >500 kB chunk warning)
```
Rust: `download_` 6/6 pass; fmt and clippy clean (inside the gate).
