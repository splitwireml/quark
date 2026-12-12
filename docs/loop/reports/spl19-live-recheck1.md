# SPL-19 live recheck round 1

Verdict: **ship**. Both prior P2 findings are **fixed**. No new ranked findings; no open findings in the reviewed diff.

Reviewed baseline HEAD `39cff4bb50b4982c89eb5139774853f83fd4060c`, all three uncommitted frontend changes, the original review, fix2 report, and binding ledger L46. `docs/loop/gate.sh` was excluded as instructed. No application or test source was changed. This report is the only authored file.

## Prior findings

- **P2 fixed — transient status assertions raced download consumption.** `frontend/tests/live/flows-browser.mjs:111-147` installs and pauses the browser clock before export. CSV and XLSX bytes and status are checked while paused. CSV remains present after 2300 ms of advancement and disappears after another 200 ms; XLSX disappears after 2500 ms. These checks bound expiry between 2300 and 2500 ms; the implementation constant remains 2400 ms. Existing filename, header, joined-row and workbook assertions remain intact.
- **P2 fixed — result-state trigger swallowed the repeat-export action.** `frontend/src/App.svelte:1363,1401-1408` keeps the panel open, clears the saved timer and message, resets format/layout/selection/error, and preserves the trigger. `frontend/src/components/organisms/ExportMenu.svelte:49-54` resets the local pane to root when a result arrives. The rapid CSV→XLSX live case proves one click exposes choices, the previous timer cannot close them, XLSX returns to root rather than sheets, and the ordinary choices toggle still closes.

## Independent probe

Executed an in-memory copy of the current flow using an absolute harness import; no probe file or source modification. Injected the original `await new Promise(resolve => setTimeout(resolve, 2700))` immediately after `const file = await csvDownload;`. Also emulated reduced motion and added assertions around the rapid-repeat path. **PASS, exit 0**, including the original join, export-content and workbook-upload steps:

```text
ok join_view_opens
probe delayed CSV consumer 2700 ms
ok csv_and_xlsx_download_with_the_first_row
probe reset aria expanded and reduced motion pass
probe keyboard reset focus pass
probe Escape after reset focus and aria pass
ok rapid_csv_then_xlsx_turns_the_result_back_into_choices
ok workbook_upload_confirms_two_sheets
```

The extra assertions verified:
- CSV result→choices retains `aria-expanded="true"` and the restored root rows compute `animation-name: none` under reduced motion.
- Focusing the trigger and activating it with Space after the XLSX result preserves trigger focus and reveals root choices with `aria-expanded="true"`.
- Escape after the reset detaches the menu, restores trigger focus and sets `aria-expanded="false"`.
- Existing clock advances past both cancelled result timers continue to leave choices open.

## Full-diff checks

- **Focus and Escape:** the reset does not replace the trigger or steal keyboard focus. Existing close logic still restores focus after a tick. The required gate also passed saved-result Escape/focus cases for CSV, Parquet, JSON and XLSX. The independent probe covers Escape after reset.
- **ARIA:** the existing DatasetHead trigger derives expanded state from `exportOpen`; reset preserves true and close sets false. The saved row remains a status and disappears when choices return.
- **Reduced motion:** the new local rule disables the unfold animation; computed style was verified. Existing global reduced-motion CSS reduces frame transition durations to 0.001 ms. Normal-motion unfold uses the existing easing and root component.
- **Timers:** reset and close clear the saved timeout; reset adds no timers. The existing measurement animation-frame effect returns cancellation cleanup. No new timer leak found in this diff; this is not an exhaustive application teardown audit.
- **Component reuse:** changes remain in App state orchestration and the existing ExportMenu organism. No duplicated controls, parallel menu or new component was introduced; existing Button, Checkbox, Icon and DatasetHead/IconButton composition is retained.
- Svelte autofixer on both changed components: no issues. It emitted effect/state and existing Map/Set suggestions; inspection found no new correctness defect from these suggestions.

## Required gates

In `/Users/mali/Development/quark-macos-baseline`, with rustup PATH prepended:

1. `PLAYWRIGHT_MODULE=$HOME/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live` — **PASS**. Charts (3), saved-result download/Escape (4), flows including rapid repeat (4), panels (3).
2. `cd frontend && npm test && npm run check` — **PASS**. 156 tests passed, zero failures; Svelte check zero errors and zero warnings.

Combined gate exit 0. Browser execution used the harness default headless WebKit against its isolated real-core fixture; this does not establish native desktop save-dialog behavior. CodeGraph was attempted first but reported no usable index, so ordinary read-only source inspection followed.

## Reviewed file identities (SHA-256)

```text
bc6f3334ca752655893444f1f7a5a88e0908924c3d0b7d6fd53e06cf9acf5b98  frontend/src/App.svelte
a86c726a1ae0f75cfb10850454e2436f3bae23a3885e97c5a34797da58d46164  frontend/src/components/organisms/ExportMenu.svelte
5b8c83e658f1ff67924acaa91101b408da5bb180352b3577131faa3aaaf7c2e6  frontend/tests/live/flows-browser.mjs
```
