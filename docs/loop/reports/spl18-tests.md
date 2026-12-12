# SPL-18 tests (spl18-tests)

**Test runner.** The frontend has no vitest. Its unit tests run on `node --test` with `--experimental-strip-types`, and nothing in the repo tests Svelte components. So the unit tests follow the existing `tests/*.test.js` style, and component behaviour is tested in the live harness. I added no dependency. Ruling needed: confirm that node:test stands in for vitest.

## Where each item lives

| Item | Where | Cause |
|---|---|---|
| Row counts have no separator | `count()` and `rangeStart`/`rangeEnd` in `App.svelte` (about line 2972), feeding `DatasetHead.svelte:63`, `PaginationFooter`, the charts and the inspectors. Also `PaginationControl.svelte:20`, `RowScrollbar.svelte:59,172` and `FilterInspector.svelte:84`. | `toLocaleString()` takes the webview's default locale. Under a POSIX locale, `(2000000).toLocaleString()` gives `2000000`. ICU only adds separators there when the caller passes `useGrouping: true`. A count past 2^53 arrives as a digit string (`shared/encode/scalar.rs`), and `count()` shows it as it came, without grouping. I could not reproduce the macOS webview's own locale: Playwright WebKit ignores POSIX locales. |
| Page box too narrow | `PaginationControl.svelte`: `input { width: 34px }`, an 11px mono `type=number`. | It has 32px of room, but "99999" takes 33px, and WebKit's stepper sits on top of the digits. You can see this at one digit in the screenshot. |
| Upload progress line is tiny | `atoms/BusyBar.svelte` (`height: 2px`), used by `SourceDisclosure.svelte` and `WelcomeScreen.svelte`. | It is a 2px line at the bottom of a 30px control. |
| Duplicate "Could not open source" | The error is built once, in Rust: `cannot_open` / `open_failed` in `runtime/state.rs`. The frontend shows it in `WelcomeScreen.svelte:50` (no View open) or in the `.error-banner` in `App.svelte:3150` (a View open). Those two branches never render together. | **Not reproduced at this commit.** See the next section. |
| Find has no counter | `organisms/CellFinder.svelte`, with `findCellValue` in `App.svelte:526`. The backend is `features/find/service.rs`. | `POST /sql/find` returns only `{match}`. Nothing counts the matches, so the frontend cannot show M. The counter needs a backend change. |
| Chart shows an empty "Choose a column" after a relaunch | `visualizeColumns` and its siblings in `App.svelte:241-247` are memory only. `resetVisualizeDraft()` clears them on every View switch. The empty state is `VisualizeStage.svelte:101`. | Dashboards (`quark.dashboards.v1`, `lib/dashboard.ts`) and versions (`quark.versioning.v2`) are saved to localStorage. The Chart canvas choice never is. |

## The duplicate error

I drove the real App in WebKit against the Rust core. I uploaded bad `.xlsx` (empty and plain text), `.parquet`, `.duckdb`, `.db`, `.json`, `.jsonl` and `.ndjson` files from both the welcome screen and the rail, with a View open. I also tried attaching bad paths.

- The text appeared once in `body.innerText` every time. Screenshots confirm it.
- Every Rust message starts with a single "Could not open source: ". Nothing wraps an `ApiError` a second time, and no `ApiError` turns back into `anyhow`.
- There is no native dialog and no Tauri-only error path: `api-transport.ts` uses the same `fetch`.

So it is neither two components nor one rendered twice, at least not now. It may have been fixed since the Linux pass, or it may come from a path I did not reach. The Linear text for SPL-18 would settle it, and workers don't read Linear. `a_failed_upload_shows_its_error_once` is therefore a **guard that passes today**, not a red test. Ruling needed: keep it as a guard, or get the repro steps.

Things I saw on the way, outside this task:
- On the welcome screen, an upload failure is headed "Could not load Quark".
- In a View, the banner's Retry calls `loadData()`, not the upload.
- The details include absolute temp paths and DuckDB's `LINE 1: CREATE VIEW …` text.

## Stubs (no behaviour change; nothing imports them yet)

- `frontend/src/lib/format.ts`: `formatCount(value, locale?)`. For now it does what `count()` does today.
- `frontend/src/lib/chart-drafts.ts`: `CHART_DRAFTS_STORAGE_KEY = 'quark.chart-drafts.v1'`, `ChartDraft = { columns: string[]; chart: ChartType | null }`, and `readChartDrafts(raw)` and `restoreChartColumns(draft, columns)`. For now these return `{}` and `[]`. Drafts are keyed by View id, like dashboards.

## Tests

All of these fail now, each for its intended reason, except where marked as a guard.

**Unit tests, `frontend/tests/polish.test.js`** (added to `npm test`):
- `a count still groups its thousands when the locale is POSIX`: `formatCount(2000000, 'en-US-u-va-posix') === '2,000,000'`.
- `a count that arrives as a digit string groups its thousands`: a digit string groups by the locale. A negative string groups too. Text that isn't a number passes through unchanged.
- `saved chart drafts read back by View id`.
- `unreadable chart drafts are dropped, readable ones kept`: covers bad JSON, a missing or non-array `columns`, a column that isn't a string, and an unknown chart type.
- `a saved choice restores its columns in the saved order`: returns the View's own `ColumnInfo` objects.
- Guards that pass now: `a row count groups its thousands`, the storage key, and `a saved choice naming a column the View no longer has restores nothing`. That last one follows L79: one missing column means the normal empty state, not a partial chart.

**Rust, `crates/quark-core/src/features/find/tests.rs`**:
- `find_reports_the_match_ordinal_and_total`. The find JSON gains a top-level `total` (the number of matching cells) and `match.ordinal` (1-based, in Next order: by row, then by the request's column order). The test checks wrap-around both ways, and `total: 0` with `match: null` when nothing matches. It reads the serialized JSON, so no stub was needed. The Python backend has no such field, so the parity pytest is unaffected.

**Live, `frontend/tests/live/polish-browser.mjs`**:
- `find_counter_counts_and_steps`: Enter and Shift+Enter step through 3 matches spread over pages 1, 6 and 12. The counter must read "1 of 3", "2 of 3", "3 of 3", then wrap to "1 of 3" and back to "3 of 3". The old counter text must be gone after each step. A missing term must show "No matches". Each text must sit **inside the input's box** (L79 asks for it inside the field). The existing status line in `panels-browser.mjs` ("Row N · city" and "No matching values in this View.") can stay as it is, so that test needs no change.
- `chart_choice_survives_a_reload`: choose city as a Bar chart, reload, reopen the View and go to Chart. The 4 bars must be drawn, city must still be pressed, and "Choose a column" must not show.
- `page_box_fits_five_digits`: the input's content width must be at least the measured width of "99999" plus 14px for the stepper. Today it is 32px against 47px.
- `counts_group_thousands_under_a_posix_locale`: an init script makes the page's default locale behave like ICU's POSIX locale, which groups only on `useGrouping: true`. Then the header must read "1,200 rows" and the footer must end "of 1,200". Today they read "1200 rows" and "of 1200". This checks that the fix reaches the screen, not only the helper.
- `upload_progress_line_is_visible`: holds the upload request, then measures the rail's `.bar` while "Uploading extra.csv…" shows. **It asks for at least 3px; the bar is 2px today.** The 3px floor is my default, so please record it in the ledger or change it. Manual QA still has to check how the line looks on macOS: H2 A3 saw no line at all, because real uploads finish faster than a paint.
- `a_failed_upload_shows_its_error_once`: guard, passes today.

The harness stops at the first failing step, as in the other passes. I checked each step separately: 5 failed for their intended reasons and the guard passed.

## Gate list

- `docs/loop/gate.sh quick find_reports_the_match_ordinal_and_total`
- `cd frontend && npm test`, and `npm run check`
- `cd frontend && PLAYWRIGHT_MODULE="$PWD/node_modules/playwright/index.mjs" node tests/live/harness.mjs polish`. Rebuild `quark-dev-server` first: `cargo build -p quark-core --bin quark-dev-server`.
- `cd frontend && PLAYWRIGHT_MODULE="$PWD/node_modules/playwright/index.mjs" node tests/live/harness.mjs panels`. This is the existing Find pass, so it must stay green.

At this commit: `npm test` gives 159 pass and 5 fail, all 5 in `polish.test.js`. `npm run check` is clean. `cargo fmt --check` and `clippy -p quark-core --all-targets -D warnings` are clean.

## Manual QA

- The upload line's look on macOS, and whether a real upload ever shows it.
- Jump to page 10,000 in a big View and look at the box, on macOS and on Windows (A4).
- The Find counter's motion and its reduced-motion path: CLAUDE.md asks for one authored moment, and no test can judge that.
- The duplicate error, if anyone can give repro steps.
