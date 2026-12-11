# SPL-19 live review — spl19-live-review2

Verdict: **fix**. Two P2 findings; no P0/P1 found. Reviewed baseline HEAD `39cff4b` and the five added lines in `frontend/tests/live/flows-browser.mjs`. Application and test sources were not edited; `docs/loop/gate.sh` was ignored.

## Findings

### P2 — New status assertions race the 2.4-second dismissal

Locations: `frontend/tests/live/flows-browser.mjs:126` and `:137`; timer starts at `frontend/src/App.svelte:1433` (`EXPORT_SAVED_MS = 2400`, line 156).

Both assertions read a transient status only after consuming the download stream (and, for XLSX, decoding the workbook). The browser timer continues while the Node test consumes the file or is delayed by scheduling. If that takes over 2.4 seconds, the status is already detached and `innerText()` waits 10 seconds for an element that will never return. Increasing that timeout cannot fix it.

Independent reproduction: executed an in-memory copy of the current flow, changing only its relative harness import to an absolute import and inserting `await new Promise(resolve => setTimeout(resolve, 2700))` immediately after `const file = await csvDownload;`. The join passed, the probe reached the delay, and the new CSV status assertion failed with:

```
Error: csv_and_xlsx_download_with_the_first_row: locator.innerText: Timeout 10000ms exceeded.
  - waiting for getByRole('group', { name: 'Export' }).getByRole('status')
```

Exit 1. This is a deliberately delayed consumer demonstrating the race, not evidence that an ordinary run flaked. No probe file was created.

Fix: install/pause the browser clock before the export, assert the result and file contents while paused, then advance the clock and assert detachment. The existing downloads live pass already demonstrates clock control. Test the pre-expiry presence and post-expiry absence explicitly. The `waitFor({ state: "detached" })` itself is a reasonable condition wait with a 10-second timeout; the vulnerable part is reaching the status assertion before the timer fires. Current detachment checks also do not establish the exact 2.4-second duration.

### P2 — Result-state trigger consumes a repeat-export action just to dismiss feedback

Locations: `frontend/src/App.svelte:1363`; `frontend/src/components/organisms/ExportMenu.svelte:95`.

Scenario: export CSV, then immediately click the still-labelled “Export data” button to export XLSX. The result replaces all format controls, but `openExport` treats it like an open choices pane and only closes it. The user must click again or wait for the result to expire. This is recoverable, not a permanent block, but the same intended action behaves differently depending on whether 2.4 seconds have elapsed.

The original harness did assume immediate closure, so it was stale relative to the implementation. That does not settle the product decision. `CLAUDE.md` asks for in-place transformations and “no motion that delays the task”; the result-to-choices transformation fits that rule better than a forced close/reopen. `aria-expanded=true` accurately describes visibility but does not require that every result-state click dismiss the surface. The Escape live tests require the result to stay open until Escape; they do not require trigger-toggle dismissal.

Fix: when the result is showing, a trigger click should cancel the saved timer, clear the result, and reset to root format choices in the same surface (including the component's local XLSX/JSON pane). Retain normal toggle behavior while choices are showing. Add a rapid CSV→XLSX test proving one trigger click reveals choices and the previous timer cannot close the reopened menu.

## Test strength and copy

All prior filename, CSV header/rows, XLSX first-row, join, and upload checks remain intact. No content assertion was weakened. The new wait does, however, avoid the rapid repeat-export scenario rather than exercise it.

`Downloaded <name>` is the correct browser-path expectation: `frontend/src/lib/downloads.ts:35-39` returns precisely that string without the desktop bridge. It is distinct from the desktop `Saved to Downloads/<name>` result. The browser string indicates the anchor-triggered download; it is not an OS save-completion acknowledgment. This flow separately consumes the actual browser download bytes.

## Verification

- Required command, in the baseline worktree: `PLAYWRIGHT_MODULE=$HOME/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live` — **PASS**, exit 0. Charts, four saved-result Escape cases, all three flow steps, and all three panel steps passed.
- Delayed-consumer probe above — **expected FAIL**, exit 1, exposing the added timing dependency.
- Svelte autofixer on `ExportMenu.svelte` reported no issues, only existing effect/state suggestions; no source changes made.
- CodeGraph was attempted first but reported no usable index; source inspection used ordinary read-only tools afterward.

The ordinary green gate supports the current happy path; it does not eliminate the reproduced race or establish rapid repeat-export usability.
