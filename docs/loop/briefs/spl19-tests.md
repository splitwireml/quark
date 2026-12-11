# SPL-19 desktop downloads, step 1: failing tests

Read `docs/loop/briefs/_rules.md` first, then `CLAUDE.md` (Atomic Design, and the motion rules), then ledger row L30 in `docs/loop/ledger.md`. L30 is binding.

The issue, from SPL-19's review of `src-tauri/src/lib.rs::on_download` and `frontend/src/App.svelte::runExport` (around line 1410):
- **Too broad:** `on_download` allows any `blob:` URL, not only blobs from the app's own origin. Use `is_app_origin`, which the navigation guard already uses, and optionally allow only `.csv`, `.xlsx`, `.parquet` and `.json` names.
- **Silent saves:** a failed save (`DownloadEvent::Finished { success: false }`) is only logged, and the export panel closes right after the anchor click. Show "Saved to Downloads/<name>", or the error, where the export was started (L30).
- **Early revoke:** `URL.revokeObjectURL` runs after 0 ms, while the WebKit download is still in progress. Revoke on Finished, or after about 60 s.
- **Untested:** removing `.on_download(...)` or widening the blob check passes CI today.

**Task:** write failing tests, and change no production code:
1. **Rust unit tests** in `src-tauri` for a pure decision function. Pick a name and signature, for example `fn allow_download(url: &str, file_name: &str, is_debug: bool) -> bool`, and stub it so the tests compile and fail, or put it behind `todo!()`. Cases:
   - an app-origin blob is allowed;
   - blobs from other origins, `http(s)` URLs and `data:` URLs are refused;
   - disallowed extensions are refused;
   - debug and release origins both work.
   Also a test that `open_window`'s builder installs the handler, if that can be checked cheaply. If it can't, say so.
2. **Frontend unit tests** (vitest, `frontend/tests/*.test.js`, in the style of the existing ones) for the export result logic, extracted to a small module under `frontend/src/lib/`, for example `downloads.ts`:
   - Finished with success yields "Saved to Downloads/<name>";
   - failure yields the error text;
   - no Tauri (browser) yields "Downloaded <name>" at once;
   - the object URL is revoked only after Finished, or after the 60 s fallback (fake timers).
   Stub the module so the tests fail.
3. **Self-test.** Describe, don't build, how `self_test.rs` gains a blob download that must finish with `success: true`. It only runs in a bundled app, in CI's `bundle` job. Note whether `QUARK_SELF_TEST=1 cargo run -p quark` can run it locally on this Mac.

**Report** `docs/loop/reports/spl19-tests.md`: the test names, the failure output, the chosen signatures, the self-test plan, and the **gate list**: cargo filters, plus `cd frontend && npm test`.
