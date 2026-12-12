# SPL-18 review (spl18-review)

**Verdict: `fix`.** There is one P1, in chart persistence: a missing column erases the saved draft. Find, the counter, the formatting and the tests are sound. The P2s are optional.

Scope: the uncommitted diff outside `docs/loop`, plus the untracked `lib/format.ts`, `lib/chart-drafts.ts`, `tests/polish.test.js` and `tests/live/polish-browser.mjs`.

## Gate (what I ran)

The disk had 19 GB free, under the 25 GB threshold, so I did **not** run the full gate. I ran these instead:

| Check | Result |
|---|---|
| `docs/loop/gate.sh quick find_reports_the_match_ordinal_and_total` | PASSED (build, fmt, clippy, architecture, the named test) |
| `cd frontend && npm test` | 165 pass, 0 fail |
| `cd frontend && npm run check` | 0 errors, 0 warnings |
| `uv run pytest tests/test_backend.py -k find_cell`, Python and `QUARK_TEST_BACKEND=rust` | 2 pass on each |
| Rebuilt `quark-dev-server`, then `harness.mjs polish panels` **three times** | 9/9 ok on all 3 runs (6 polish, 3 panels). Stable. |
| Spot check by hand: a scratch pytest against both backends (NULL cells, mixed case, the integer `12` cast to text, columns requested as `[c, a, b]`, 8 Next and 8 Previous steps with wrap-around) | The Python and Rust outputs are **byte-identical**. Next gives ordinals 1..6 and then wraps to 1; Previous gives 6..1 and then wraps to 6; total is 6 throughout. |

## Findings

### P1-1. A missing column permanently erases a View's saved chart choice

`App.svelte` `setCanvasMode` → `restoreVisualizeDraft()` → `loadVisualize()` → `persistChartDraft()`.

If any saved column is missing from `result.columns`, `restoreVisualizeDraft` sets `visualizeColumns = []` and `visualizeChart = null`. The empty state is correct (L79). But `setCanvasMode('chart')` then calls `loadVisualize()`, whose first line is `persistChartDraft()`. That writes `{columns: [], chart: null, …}` over the saved draft.

**Failure scenario:** View A has "city as a Bar chart" saved. The user switches to an older version that has no `city`, or applies a Group by so that `result.columns` becomes the aggregate's columns, or runs SQL in the View that leaves out `city`. They open Chart: it's empty, as intended. They return to the version or query that has `city` and open Chart: it shows "Choose a column". The saved choice is gone for good, including after a relaunch. The brief requires the draft to survive a missing column, and this code doesn't.

**Fix:** don't persist the result of a restore that failed. Two ways:
- `persistChartDraft` skips the write while the in-memory state is the fallback that `restoreVisualizeDraft` produced, for example with a `restoredFromMissing` flag that the first real user edit clears.
- Or `setCanvasMode` calls the fetch part of `loadVisualize` without persisting.

**Missing test:** a live or unit step: save a draft, open Chart on a result that lacks the column, then open Chart on a result that has it again; the bars must be drawn. No current test covers this. The code worker's temporary probe checked only that the empty state appears.

### P2-1. The count is paid on every Next and Previous, not only on a new search

Rust `find_cell` → `match_counts` runs a second full `contains(lower(CAST …))` scan over every searched column on every step. Python does it in one query with `matches AS MATERIALIZED`. That is roughly double the work per step. The cost is not paid on keystrokes: `onTerm` only resets, and searching waits for Enter or Next.

The cost is within L80: 55–214 ms extra on 1M × 10 in a debug build. But it is avoidable. While `cellSearchKey` is unchanged, the next ordinal is the previous one ±1, wrapping modulo `total`. So the backend only needs to count when `after_row = -1`, or the frontend can reuse `total` and derive the ordinal. Optional. Record it in the ledger if you keep it as is.

### P2-2. Rust numbers the View twice in the `Building` state

`service.rs` `match_counts` reuses `source.prefix`. While the numbered table is `Building`, that prefix is `WITH numbered AS MATERIALIZED (SELECT row_number() OVER () …)`. So the count query re-materializes the whole View a second time.

`row_number() OVER ()` has no `ORDER BY`. For a View without a deterministic order (a parallel scan with no ORDER BY), the two runs can number the rows differently. The ordinal would then not match `found.row`, and the counter could read, say, "3 of 12" for the cell that Next visits first.

This happens only when a search overlaps another request that is building the same table, so it's rare. **Fix:** fold the count into the search query, as Python does, so that one statement numbers the rows once.

### P2-3. The page box clips six digits

`PaginationControl.svelte` sets `width: calc(5ch + 18px)`. With the default `pageSize` of 100, a View of 10M rows has 100,000 pages. Six mono digits at 11px need about 40px. The box gives about 36px of text room once WebKit's stepper (about 14px) is taken out. So "100000" scrolls inside the input and loses its first digit.

L79 scoped five digits, so this isn't a regression. But the brief asked about six. **Cheap fix:** size the box from the page count's length, `style:width={\`calc(${String(totalPages).length}ch + 18px)\`}` with a minimum of 5ch, or use `6ch`.

### P2-4. The counter goes stale after the View changes under it

`resetCellSearch` clears the counter on a term change, a View switch or closing the finder. It does not clear it on a filter, sort, dedupe or version change. "2 of 3" stays in the field until the next Find, and it may now be wrong. The old status line ("Row N · city") behaved the same way before this change. The counter makes it worse because it makes a numeric claim. **Fix:** call `cellSearchCounter = ''` wherever `currentQueryKey()` changes, or compute the counter only while `cellSearchKey` matches the current key.

### P2-5. "No matches" is announced twice

The counter's `aria-live="polite"` region and the finder's `role="status"` update on the same tick: "No matches" and "No matching values in this View." A screen reader hears both. On a hit it hears "2 of 3" and then "Row 6 · city", which is fine. On a miss, drop one of the two: leave the status empty when the counter says "No matches", or give the counter `aria-live="off"` on a miss.

The success announcement does work. The `{#key counter}` block replaces the node inside the live region, so "2 of 3" is read.

### P2-6. `TextInput` gained a second trailing layout

The atom already had a `trailing` slot, which sits inside the field's border, in the flow. `trailingOverlay` adds an absolutely positioned variant with two magic defaults (`--input-width: 240px`, `--trailing-space: 100px`) and `padding: 0` on the field. It works, and the counter does sit inside the field as L79 asks. Reusing the atom instead of the old raw `<input>` is a good step under Atomic Design.

But the plain `trailing` slot, with a fixed field width, would probably have done the same job without a second mode in the atom. Keep it if the overlay is needed to stop the text reflowing as the counter changes width. Otherwise consider removing it. No behaviour risk.

### P2-7. Some non-count numbers still don't group under a POSIX locale

`compact()` (`App.svelte:3013`), which formats stats min/max and bin labels, and `lib/visualize.ts:262`, which formats chart axis and value labels from 1000 to 9999 in standard notation, still use `Intl.NumberFormat(undefined, …)` without `useGrouping: true`. They aren't row counts, so they're outside L79. They show the same symptom as the original bug under the macOS webview's POSIX locale. Note it for SPL-28's manual QA, or pass `useGrouping: true` in both.

### Checked with no finding

- **Find correctness.** `total` and `ordinal` use the same `matches_sql` as the search. So NULLs (`contains(NULL)` is NULL and filtered out), case (`lower` on both sides) and the `CAST … AS VARCHAR` agree with what Next visits. The ordinal is `count(*) FILTER ((r, c) <= found)`, in `(row, request column index)` order, which is exactly the `ORDER BY r, c` of Next. Wrap-around is correct because the ordinal is computed from the found cell, not from the cursor. The count runs inside the same `engine.read` closure as the search, so it uses the same locked connection. The cost has an ignored probe test that can be run (L80).
- **Parity.** Python and Rust give identical output on the spot check and in `test_find_cell_reports_cell_ordinals_and_totals`, whose columns `["b", "a"]` exercise multi-column ordering within one row.
- **Counter motion.** One authored moment: a 140 ms settle of 2px plus opacity, on an ease-out curve. It has a `prefers-reduced-motion` path (`animation: none`). It sits inside the field, not beside it.
- **Draft shape.** Drafts are keyed by View id (`crypto.randomUUID()`), so a rename keeps the draft and two projects never collide. `readChartDrafts` drops anything unreadable, including each optional sibling. The frontend has no View or project deletion, so entries are bounded by the number of Views ever charted, the same growth class as `quark.versioning.v2` and dashboards. Orphans from projects removed on the backend aren't pruned. They're small, and I'm noting this, not raising a finding.
- **`resetVisualizeDraft`.** It still runs on View switch and `clearWorkspaceState`. It now also invalidates in-flight chart responses. It sets `canvasMode = 'rows'` before anything can persist, and `persistChartDraft` skips `selectedDataset === ''`, so neither a View switch nor a project switch overwrites another View's draft.
- **Formatting.** `formatCount` passes `useGrouping: true` to both `Number` and `BigInt.prototype.toLocaleString`. WebKit has supported options on the BigInt form since Safari 14. Non-numeric strings pass through unchanged. Every row-count site that used `toLocaleString` now goes through it.
- **The upload line** is 3px, as L80 accepted.
- **Tests aren't vacuous.** The POSIX, BigInt-string and draft-validation unit cases fail against the stubs (per the tests report). The live steps measure real geometry and pressed state, and they were stable across 3 runs.

## Scratch

Spot-check files are in `/private/tmp/claude-501/s/694353916981/scratchpad/spot/`, deleted after the report.
