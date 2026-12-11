# SPL-19: fix the live end-to-end regression

Read `docs/loop/briefs/_rules.md` first, including its disk rule. One difference: **work in `/Users/mali/Development/quark-macos-baseline`**, a detached checkout of the SPL-19 branch at `39cff4b`. Don't touch `/Users/mali/Development/quark-macos`, except to write your report to `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-fix.md`. Commit nothing.

**Failure.** PR #13's CI `live` job fails:

```
csv_and_xlsx_download_with_the_first_row: locator.click: Timeout 10000ms exceeded.
```

The same job passes on PR #12, so SPL-19's change broke it. SPL-19 made the Export panel show "Saved to Downloads/<name>" in place for 2.4 s, then close (ledger L30 and L31, and `docs/loop/reports/spl19-code.md`).

**Task.**
1. **Reproduce locally**, the way CI's `live` job does:
   - `cargo build -p quark-core --bin quark-dev-server --locked`;
   - Playwright 1.56.1 in `~/.cache/quark-pw`: `npm install --no-save --prefix ~/.cache/quark-pw playwright@1.56.1`, then `npx --prefix ~/.cache/quark-pw playwright install webkit`;
   - `PLAYWRIGHT_MODULE=~/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live`.
   Build the frontend first if `dist` is missing.
2. **Diagnose** which click times out and why.
3. **Decide where the fault is.** The app may be wrong, for example the result pane blocks a control that users need straight after exporting. Or the harness may be out of date, for example a step that expected the panel to close immediately. Prefer fixing the app if a real user would also be blocked. If the harness only encoded the old behaviour, update it to the new behaviour without weakening what it checks. Follow `CLAUDE.md`'s motion and Atomic Design rules for any UI change.
4. **Gate:**
   - the full live harness passes locally;
   - `cd frontend && npm test && npm run check && npm run build`;
   - `cargo test -p quark --locked -- download_`.

**Report:** the root cause, with evidence; your app-or-harness call and why; the diff summary; and the gate tails.
