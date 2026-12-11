# SPL-19 desktop downloads, step 4: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report. You may read anything in the repo.

**Scope:** the uncommitted diff (`git diff` plus untracked files). Context: ledger rows L30 and L31, `CLAUDE.md` (Atomic Design and motion), and the reports `docs/loop/reports/spl19-tests.md` and `spl19-code.md`.

The diff contains:
- `allow_download` (app-origin blobs and export extensions only), wired into `on_download`;
- the Finished result sent to the page through `Webview::eval`;
- `frontend/src/lib/downloads.ts` (`downloadBlob`, with the 60 s fallback);
- the Export control showing the result in place, in `ExportMenu` and `App.svelte`;
- the self-test blob download, with cleanup.

Look for:
1. **Security.**
   - Any way a non-app origin, or another file type, still gets saved.
   - Injection through `eval`: file names or paths with quotes, `</script>` or Unicode.
   - Path disclosure to the page.
   - The self-test cleanup deleting anything other than its own file.
2. **Correctness.**
   - Concurrent exports, so two downloads in flight.
   - Matching a Finished event to the right promise, including when the macOS path is `None`.
   - Duplicate names, where WebKit adds " (1)".
   - The fallback racing the event.
   - Global cleanup and leaks.
3. **UI.**
   - The control answers in place.
   - Reduced motion is respected.
   - Atomic Design is respected, with no duplicated components.
   - Focus and accessibility: the result is announced, for example via `aria-live`.
4. **Tests** that would still pass if the handler were removed or the origin check widened.

Run:
- `docs/loop/gate.sh quick download_`;
- `cd frontend && npm test && npm run check`.

**Report** `docs/loop/reports/spl19-review.md`: ranked findings (P0, P1 or P2, each with an ID, file:line, a failure scenario and a fix), the gates, and a verdict: `ship` or `fix`.
