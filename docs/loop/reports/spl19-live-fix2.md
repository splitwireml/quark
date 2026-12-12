# SPL-19 live fix round 2 — spl19-live-fix2

Worktree: `/Users/mali/Development/quark-macos-baseline` (HEAD `39cff4b`, uncommitted). Nothing committed. `docs/loop/gate.sh` untouched. Fixes both P2s from `spl19-live-review.md` per L46.

## Changes

**`frontend/src/App.svelte`**
- `openExport`: if the panel is open **and** a result shows, call the new `showExportChoices()` and return. The open-choices toggle (`closeExport`) is unchanged.
- `showExportChoices()`: `clearTimeout(exportSavedTimer)`, clears `exportSaved`, resets format to CSV, JSON layout to rows, sheet keys to `['current']`, and clears the error. The panel stays open; the loaded `exportOptions` and `exportTrigger` are kept.

**`frontend/src/components/organisms/ExportMenu.svelte`**
- New `$effect`: when `saved` appears, the local `pane` resets to `'root'` and `fromSaved` is set. Clearing the result therefore always shows the root choices, never the XLSX or JSON pane it came from.
- `fromSaved` is cleared on close and in `backToRoot`, so the ordinary back slide is unchanged.
- Side effect: an XLSX result now shows at the root width (244 px), not the sheets width (288 px). The frame narrows as it shrinks to the result row, so turning back into the choices only changes the height.

**`frontend/tests/live/flows-browser.mjs`**
- `csv_and_xlsx_download_with_the_first_row`:
  - Installs Playwright's clock and pauses it before the first export, the same way the downloads pass does.
  - Asserts each status while the clock is paused.
  - CSV: advances 2300 ms and asserts the status is still there, then 200 ms more and asserts the panel is detached. This also pins the 2.4 s duration.
  - XLSX: advances 2500 ms and asserts the panel is detached.
  - Every filename, CSV header and row, and XLSX first-row assertion is kept.
- New `rapid_csv_then_xlsx_turns_the_result_back_into_choices`, with the clock still paused:
  1. Exports CSV and waits for the result. Advances 1 s.
  2. One trigger click: the status is gone and the root choices (CSV, Excel workbook) show.
  3. Advances 2500 ms, past the CSV timer: the choices are still open.
  4. Exports XLSX and checks the filename, first row and status.
  5. Clicks the trigger: the root choices show, not the sheets pane.
  6. Advances 2500 ms: still open.
  7. Clicks the trigger with the choices showing: the panel closes (the toggle is unchanged).
  8. Resumes the clock for the upload step.
- Mutation check: with the `openExport` branch disabled, the live harness fails with a `TimeoutError` in `flows-browser.mjs`. Source restored afterwards.

## Transition

Returning from the result, the root rows get `.from-saved`: a 180 ms `unfold` (opacity 0 to 1, `translateY(-6px)` to none) on the panel's existing easing `cubic-bezier(0.32, 0.72, 0, 1)`. The panel's height morph runs at the same time, so the choices seem to unfold down out of the result row and the frame grows around them. This is the one authored moment. Opening and the sheets/JSON back slide are unchanged.

Reduced motion: a local `@media (prefers-reduced-motion: reduce) { .rows.from-saved { animation: none; } }`, on top of the global `app.css` rule that zeroes durations.

## Gate tails

`PLAYWRIGHT_MODULE=$HOME/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live` — exit 0:
```
# charts-browser.mjs
ok every_chart_kind_renders
ok dashboard_survives_a_filter_change
ok no_failed_requests
# downloads-browser.mjs
ok download_saved_csv_escape_restores_trigger_focus
ok download_saved_parquet_escape_restores_trigger_focus
ok download_saved_json_escape_restores_trigger_focus
ok download_saved_xlsx_escape_restores_trigger_focus
# flows-browser.mjs
ok join_view_opens
ok csv_and_xlsx_download_with_the_first_row
ok rapid_csv_then_xlsx_turns_the_result_back_into_choices
ok workbook_upload_confirms_two_sheets
# panels-browser.mjs
ok stats_panel_matches_the_api
ok filter_values_search_and_apply
ok find_next_previous_and_wrap
```

`cd frontend && npm test && npm run check && npm run build`:
```
# tests 156
# pass 156
# fail 0
svelte-check: COMPLETED 476 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS
✓ built in 1.28s   (existing >500 kB chunk warning only)
```
After the final comment-only edit to `ExportMenu.svelte`, `npm run check` was re-run: still 0 errors and 0 warnings.
