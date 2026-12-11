# SPL-19 desktop downloads, step 2: code

Read `docs/loop/briefs/_rules.md` first, then `CLAUDE.md` (Atomic Design, the motion rules and `prefers-reduced-motion`), ledger rows L30 and L31 (binding), and the tests report `docs/loop/reports/spl19-tests.md`. That report holds the stubs `src-tauri/src/downloads.rs` and `frontend/src/lib/downloads.ts`, the test names, and the self-test plan.

**Task:**
1. **`allow_download`:** implement it. Only app-origin blobs, reusing `is_app_origin`, and only the csv, xlsx, parquet and json extensions. Wire it into `on_download`.
2. **On Finished:** call `Webview::eval` with `window.__quarkDownloadFinished?.({...})`, passing `url`, `success` and the file name, serialized with `serde_json`. Keep the error logging.
3. **`frontend/src/lib/downloads.ts` (`downloadBlob`):**
   - resolve with "Saved to Downloads/<name>" on success;
   - reject with the error on failure;
   - in the browser with no Tauri, resolve "Downloaded <name>" at once;
   - revoke the URL on Finished, or after the 60 s fallback (L31);
   - register and clean up the global.
4. **`App.svelte` `runExport`:** the Export control turns into the result in place.
   - Use or compose existing atoms and molecules: no new one-off markup, and no duplicates.
   - Use one short authored transition, with a reduced-motion path.
   - Don't close the panel before the result shows.
   - Then return to the normal state on a sensible trigger, such as a timeout or the next interaction. Pick one and note it.
5. **Self-test:** implement the plan from the tests report (the blob download, Finished-gated, with cleanup of its own file). Verify it locally if you can: `cd frontend && npm run dev`, then `QUARK_SELF_TEST=1 cargo run -p quark`. Report whether it exits 0. If the dev server's origin blocks it, say exactly why.

**Gate:**
- `docs/loop/gate.sh quick download_`;
- `cd frontend && npm test && npm run check && npm run build`.

**Report** `docs/loop/reports/spl19-code.md`: the changes, the UI behaviour (with a short description of the transition), the self-test result, and the gate tails.
