# SPL-19 live: fix round 2

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `CLAUDE.md` (the motion and Atomic Design rules).

**Work in** `/Users/mali/Development/quark-macos-baseline`, the SPL-19 branch, which carries the previous worker's uncommitted harness change. Write your report to `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-fix2.md`. Commit nothing. Leave `docs/loop/gate.sh` there alone.

Read `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-review.md` and ledger row L46 in `/Users/mali/Development/quark-macos/docs/loop/ledger.md`. L46 is binding.

1. **App** (`App.svelte` `openExport`, and `ExportMenu.svelte`): while the result shows, a click on the trigger:
   - cancels the saved timer;
   - clears the result;
   - resets to the root format choices in place, including the component's local XLSX or JSON pane.
   When choices are showing, the trigger toggles as it does today. Give the change one short authored transition, with a reduced-motion path.
2. **Harness** (`frontend/tests/live/flows-browser.mjs`):
   - use Playwright's clock: install or pause it before the export, as the downloads live pass already does;
   - assert the status while the clock is paused;
   - advance past 2.4 s and assert the panel closed.
   - Add a rapid CSV-then-XLSX test: one trigger click during the result shows the choices, and the old timer can't close the reopened menu.
   Keep every existing content assertion.
3. **Gate:**
   - the full live harness: `PLAYWRIGHT_MODULE=$HOME/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live`;
   - `cd frontend && npm test && npm run check && npm run build`.

**Report:** the changes, the transition description, and the gate tails.
