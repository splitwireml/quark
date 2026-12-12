# spl19-live-fix

Worktree: `/Users/mali/Development/quark-macos-baseline` (detached at `39cff4b`). Nothing committed. The pre-existing uncommitted change to `docs/loop/gate.sh` there is not mine and was left untouched.

## Root cause

Reproduced locally the way CI's `live` job runs it. Playwright 1.56.1 and WebKit 26.0 were installed in `~/.cache/quark-pw`, and `quark-dev-server` was built from this checkout. The failure:

```
Error: csv_and_xlsx_download_with_the_first_row: locator.click: Timeout 10000ms exceeded.
  - waiting for getByRole('group', { name: 'Export' }).getByRole('button', { name: /^Excel workbook/ })
  at ... flows-browser.mjs:127
```

So the click that times out is the **Excel workbook** button on the step's second `open()`.

How it happens:
- Before SPL-19, `runExport` called `closeExport()` once the download started.
- SPL-19 keeps the panel open and shows the "Saved" or "Downloaded" result for `EXPORT_SAVED_MS = 2400`, with the trigger still at `aria-expanded=true`.
- The harness's `open()` then clicks the "Export data" trigger again.
- `openExport` starts with `if (exportOpen) { closeExport(); return; }`. That is a disclosure toggle, so this click closes the panel instead of opening a fresh one.
- The `Export` group is gone, and the wait for "Excel workbook" times out.

A probe (scratch script, deleted since) confirmed this in WebKit:

```
after csv: expanded= true status= Downloaded orders.csv
after 2nd click: expanded= false menu count= 0
```

## Call: fix the harness, not the app

- The trigger is a disclosure button. It shows `aria-expanded=true` while the result is on screen, so closing on a click is correct, consistent behaviour, and SPL-19's own `downloads-browser.mjs` relies on that open state.
- A real user is not blocked. The panel closes by itself after 2.4 s, Escape or an outside click close it sooner, and a second click on Export opens the menu.
- Making an expanded trigger reopen the panel instead would break toggle semantics. Nothing a user needs is hidden.
- The harness step simply encoded the old "panel closes as soon as the download starts" behaviour.

## Diff

`frontend/tests/live/flows-browser.mjs`, +5 lines. Nothing was removed or loosened. After each download, the step now asserts the new behaviour and then waits for the panel to close by itself:
- after the CSV download: `assert.equal(status.trim(), "Downloaded <suggested filename>")`, then `menu.waitFor({ state: "detached" })`;
- after the XLSX download: the same, with `"Downloaded quark-export.xlsx"`.

This also adds coverage of the 2.4 s auto-close in the real App. `downloads-browser.mjs` pauses the clock, so it only exercises Escape.

## Gate

| Command | Exit |
|---|---|
| live harness (`PLAYWRIGHT_MODULE=… npm --prefix frontend run test:live`) | 0 |
| `npm test` | 0 |
| `npm run check` | 0 |
| `npm run build` | 0 |
| `cargo test -p quark --locked -- download_` | 0 |

The live harness passed twice in a row. Output tails:

```
# flows-browser.mjs
ok join_view_opens
ok csv_and_xlsx_download_with_the_first_row
ok workbook_upload_confirms_two_sheets
# panels-browser.mjs
ok stats_panel_matches_the_api
ok filter_values_search_and_apply
ok find_next_previous_and_wrap
```

- `npm test`: 156 pass, 0 fail.
- `npm run check`: 476 files, 0 errors, 0 warnings.
- `cargo test`: 12 `download_*` tests passed, 0 failed.
