# SPL-18 recheck round 1 (spl18-recheck1)

**Verdict: `ship`.** No P0 or P1 is left. P1-1 is fixed and holds through an in-app version switch, through a View with SQL that leaves out the column, and through Aggregate. P2-1 to P2-7 are each done as L81 decided. Two new P2 notes follow. Neither blocks the ship.

## Gate

| Check | Result |
|---|---|
| `docs/loop/gate.sh quick features::find::tests` | GATE PASSED: build, fmt, clippy, 11 architecture tests, 12 Find tests (the timing probe is ignored) |
| `npm test` | 167 pass, 0 fail |
| `npm run check` | 0 errors, 0 warnings |
| `harness.mjs polish panels` (the server was rebuilt first) | 11/11 ok: 8 polish and 3 panels |
| `pytest tests/test_backend.py -k find_cell`, Python and `QUARK_TEST_BACKEND=rust` | 2 pass on each |

## P1-1: the saved chart choice survives a missing column. Fixed.

`persistChartDraft` returns early while `restoredFromMissing` is set. `restoreVisualizeDraft` sets the flag only when a draft exists and one of its columns is missing. `resetVisualizeDraft` clears it, and so does every chart-edit handler (column, layout, grain, role, chart, metric, card, formula and clear formula). The only other path that calls `loadVisualize`, `loadData` in Chart mode, saves the in-memory state. That state is either the untouched restored choice or the guarded fallback, so it never erases the draft.

**I reran the scenario by hand in a live scratch pass** (WebKit against the Rust core):

1. I saved "city as a Bar chart": 4 bars.
2. I added a child version without `city` to the View's history and opened it. Chart shows "Choose a column", and the saved draft is byte-identical.
3. I clicked **Previous version** while staying on Chart: the draft is unchanged. Then Rows, then Chart: 4 bars.
4. **Next version**, then Rows, then Chart: the fallback shows and the draft is unchanged. **Previous version**, then Rows, then Chart: 4 bars.
5. **A real edit on the fallback saves again.** I clicked `note`, and the draft's columns are now `["note"]`. After a reload, 2 bars.

**SQL without the column:** the committed live step `chart_choice_survives_a_missing_column` covers it, and it passes. In the app, "Run & save View" and Aggregate both run the query and then call `addView`, which makes a **new** View id. The original View's draft is saved before the switch, unchanged, and nothing writes to it after. **Group by** is the Aggregate path. It can never write the empty fallback over the source View's draft.

## P2-1 and P2-2: the count comes from the search statement. Fixed. The two backends match.

Rust `search_source` now runs one statement: `matches AS MATERIALIZED`, then `chosen` (the cursor ordering, `LIMIT 1`), then a `LATERAL` count over the same `matches`. `match_counts` is gone. In the `Building` state the prefix `WITH numbered AS MATERIALIZED (…)` is joined with `, matches AS …`, so the View is numbered once per request. The ordinal is `count(*) FILTER ((r, c) <= chosen)`, which is the `r ASC, c ASC` order that Next visits. Previous reports the same positional ordinal. Wrap-around comes from the chosen cell, not from the cursor. With no match, the cross join returns no rows, which gives `{total: 0, match: null}`.

The Python query in `backend/app.py` is the same SQL text, clause for clause. The ordinal and total tests pass on both backends. `find_building_numbers_the_view_once_for_match_and_counts` uses a sequence in a volatile View, so a second evaluation would change the result. That makes the test a real detector of the old double numbering.

## P2-3 to P2-7: each done as L81 decided

- **P2-3:** `pageInputWidth` gives `max(5, digits)ch + 18px`. The unit cases at 99,999, 100,000 and 1,000,000 pages pass.
- **P2-4:** the existing `currentQueryKey()` effect now calls `resetCellSearch()`, which aborts the search and clears the match, notice and counter. The key covers filters, sorts, dedupe, SQL and the version. The live step `find_counter_clears_when_a_filter_changes_the_result` passes.
- **P2-5:** on a miss the counter's `aria-live` is `off`, so only the `role="status"` line speaks. I didn't check this with VoiceOver; only the DOM was checked.
- **P2-6, keeping `trailingOverlay`:** L81 let the code worker decide, and I accept the reasoning. The plain `trailing` slot is in the flow, so the field or the Previous and Next buttons would move as the counter changes between empty, "2 of 3" and "No matches". The live assertions show that the input and button boxes stay identical across all of those states. The mode is opt-in and the other 6 `TextInput` users don't change. The magic defaults (240px, 100px) remain, but the finder overrides `--trailing-space` from the counter's length.
- **P2-7:** both `compact()` (App) and `formatTick` (`visualize.ts:262`) now pass `useGrouping: true`. They have unit and live POSIX coverage.

## New, from the diff since the review

### P2-a. After a version switch on the Chart canvas, the fallback stays up until you toggle the canvas

Start on Chart with the fallback (the version has no `city`). Click Previous version to a version that has `city`. `loadData` calls `loadVisualize`, but nothing calls `restoreVisualizeDraft` again, so the canvas still says "Choose a column". The saved choice comes back after Rows, then Chart. **No data is lost:** the draft stays intact. Possible fix: call `restoreVisualizeDraft()` in `loadData`'s Chart branch while `restoredFromMissing` is set. Optional.

### P2-b. `addView` changes `selectedDataset` without resetting the chart canvas

This happens when you run "Run & save View" or Aggregate while on Chart. The new View inherits the old View's chart state on screen, and the first chart edit saves it under the new View's id. The draft for the source View isn't touched. The canvas carried over like this before drafts were added. The only new part is that the inherited state can now be saved. Optional. Record it as accepted, or call `resetVisualizeDraft()` in `addView`.

## Scratch

The live probe was `/private/tmp/claude-501/s/111243511889/scratchpad/live/recheck-browser.mjs`. I deleted it after this report. The harness removed its own server, browser and data directory.
