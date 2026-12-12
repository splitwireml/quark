# SPL-18 fix round 1 — spl18-fix1

**PASS.** Addressed P1-1 and P2-1 through P2-7 per binding L81. All required gates pass. No commits, branch changes, remotes, Linear access, credentials, or other agents. Existing dirty work was preserved.

## Fixes

- **P1-1:** `restoredFromMissing` prevents the empty fallback from overwriting a saved chart draft. Restore sets the guard when a saved column is missing; reset and the first real chart edit clear it. Every chart-edit callback clears it, including card presentation and formula edits. The live test saves a city Bar chart, replays the same View with a real SQL projection lacking city, opens the empty Chart, restores the original projection, and verifies all four bars return. It also edits the fallback to note and verifies that this new choice persists and draws after reopening.
- **P2-1/P2-2:** Rust now uses one statement with `matches AS MATERIALIZED`, a chosen cell, and a lateral aggregate over those same matches, matching Python's strategy. The separate production `match_counts` query is gone. A `Building` source numbers the View once, so the cell, total and ordinal all describe the same evaluation. An empty match set still returns `total: 0` and `match: null`.
- **P2-3:** `pageInputWidth(totalPages)` sizes the page input from the digit count with a five-digit minimum. Unit cases cover 1, 99,999, 100,000 and 1,000,000 pages; the existing live geometry check remains intact.
- **P2-4:** the existing query-key invalidation effect now resets Find too. The key covers node, SQL, filters, sorts, dedupe and page size. In-flight searches are aborted and the old match, notice and counter cleared. The live step verifies a filter clears `1 of 3`, the next Find returns `1 of 2`, clearing the filter clears that count, and Find returns `1 of 3` again.
- **P2-5:** on a miss the counter has `aria-live="off"`; the existing status region announces “No matching values in this View.” Successful counters retain their polite live region. The live test verifies these DOM semantics; actual screen-reader speech was not measured.
- **P2-6 — keep `trailingOverlay`:** the overlay keeps the input and adjacent actions fixed as the counter changes from empty to a count to the longer “No matches” text. The ordinary trailing slot participates in the field's intrinsic sizing; reusing it without another width constraint would grow the field or move the actions. The added live assertions compare the input and Previous-button bounding boxes before any counter and after every Next/Previous count and miss: all are identical. Keeping the existing atom mode satisfies the in-input geometry contract without introducing another width mode. No new TextInput edit was needed in this round.
- **P2-7:** explicitly request `useGrouping: true` in App's stats/bin formatter and `formatTick`. A POSIX-default unit test covers positive and negative four-digit chart values, and the live POSIX step verifies the stats maximum displays `1,199`.

## RED → GREEN and mutation evidence

Each behavior test was run before its corresponding implementation change; no existing assertion was weakened or removed.

| Test | Before fix | After fix |
| --- | --- | --- |
| `chart_choice_survives_a_missing_column` | Failed: saved `columns:["city"], chart:"bar"` became `columns:[], chart:null` | PASS, including restored bars and first real edit |
| `find_building_numbers_the_view_once_for_match_and_counts` | Failed: expected total 4, got 0 | PASS |
| `the page box fits the page count with a five digit minimum` | Failed: width helper absent | PASS with exact five/six/seven-digit width expectations |
| `find_counter_clears_when_a_filter_changes_the_result` | Failed: counter remained `1 of 3` after filter | PASS |
| Miss announcement assertion in `find_counter_counts_and_steps` | Failed: counter live mode was `polite`, expected `off` | PASS |
| `chart values group four digits when the default locale is POSIX` | Failed: `1234`, expected `1,234` | PASS |
| Stats maximum assertion in `counts_group_thousands_under_a_posix_locale` | Failed: `0 — 1199` lacked `1,199` | PASS |

**P1-1 mutation:** temporarily removed only `|| restoredFromMissing` from `persistChartDraft`'s skip condition. The live regression failed again at “opening the fallback must preserve the saved draft,” with the original city choice replaced by the empty draft. Restored the guarded file before continuing; the final complete live pass passes.

The Rust Building regression uses a DuckDB sequence in a volatile four-row View. Its first evaluation contains four matching cells; a second evaluation contains none. It forces the Building path through the existing numbered-cache boundary, then checks the public `find_cell` response: total 4, row 0, ordinal 1. This deterministically detects the old separate evaluation.

## Validation

All cargo commands used rustup first on PATH and `CARGO_INCREMENTAL=0`. No release build. The disk had about 19 GiB free; the requested targeted checks and core suite were run, without an unsolicited full workspace gate.

| Command/check | Result |
| --- | --- |
| `docs/loop/gate.sh quick features::find::tests` | PASS: fmt, workspace/all-target clippy with warnings denied, all 11 architecture tests, 12 Find tests; explicit timing probe ignored here |
| `cd frontend && npm test` | PASS: 167 tests |
| `cd frontend && npm run check` | PASS: zero errors and warnings |
| `cargo test -p quark-core --locked` | PASS: 597 tests total, zero failures, 18 ignored (17 existing performance tests plus the explicit timing probe) |
| `cargo build -p quark-core --bin quark-dev-server --locked` | PASS, before the final live and Rust parity passes |
| `cd frontend && PLAYWRIGHT_MODULE="$PWD/node_modules/playwright/index.mjs" node tests/live/harness.mjs polish panels` | PASS: 8 polish steps and 3 panels steps against the rebuilt server |
| `uv run pytest -q tests/test_backend.py -k find_cell` | PASS: 2 tests against Python |
| `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py -k find_cell` | PASS: 2 tests against rebuilt Rust |
| `cargo test -p quark-core --locked find_count_cost_on_one_million_rows_ten_columns -- --ignored --nocapture` | PASS, explicitly rerun after moving the probe to its final test file |
| Svelte autofixer on App, PaginationControl and CellFinder | No issues. Suggestions concern existing maps/actions and the query invalidation effect; no unrelated refactor |
| `git diff --check` | PASS |

The initial quick gate found the expanded `find/tests.rs` exceeded the 400-line test cap (434 lines). Moved only the timing probe into `find/tests/timing.rs`, included from the sibling `tests.rs`, which is now 385 lines. The final gate passes without exceptions or weakened architecture checks.

Inspected live WebKit screenshots at 1280×900 and 1024×768: the counter remains inside the focused field, with the established layout and typography. A scratch live assertion also confirmed `animation-name: none` with reduced motion. Screenshots and scratch script were removed after inspection.

## 1M rows × 10 columns timing

The explicit ignored probe builds 1,000,000 rows × 10 VARCHAR columns, prepares the numbered table, then measures five pairs of (a) the previous search shape without counts and (b) the new combined production search. Each pair checks the selected row and the new total/ordinal. Thus the subtraction measures the added counting cost; it excludes cache creation, metadata validation and HTTP overhead. Dense strings contain the column and row identity; `needle` appears every 100,000 rows in each column.

Final-run samples, milliseconds:

| Term / matching cells | Combined search | Baseline without counter | Added cost |
| --- | --- | --- | --- |
| `needle` / 100 | 24.172, 24.946, 27.699, 29.281, 23.113 | 25.787, 23.635, 22.916, 33.989, 22.054 | -1.615, 1.311, 4.783, -4.708, 1.059 |
| `cell` / 9,999,900 | 97.092, 78.573, 77.310, 76.672, 87.762 | 55.435, 51.935, 49.818, 50.897, 48.368 | 41.657, 26.638, 27.492, 25.775, 39.395 |

Maximum added cost: **4.784 ms sparse / 41.658 ms dense**, below L80's approximate 300 ms debug allowance. An earlier isolated run measured 0.763 / 29.184 ms maxima; the final run overlapped live browser work. Negative differences reflect ordinary timing noise, not a guaranteed speedup. These are local debug measurements, not total request latency or a guarantee for other machines or View widths.

## Files changed by this worker

1. `crates/quark-core/src/features/find/service.rs`
2. `crates/quark-core/src/features/find/tests.rs`
3. `crates/quark-core/src/features/find/tests/timing.rs` — new, timing-only test split
4. `frontend/src/App.svelte`
5. `frontend/src/components/molecules/PaginationControl.svelte`
6. `frontend/src/components/organisms/CellFinder.svelte`
7. `frontend/src/lib/format.ts`
8. `frontend/src/lib/visualize.ts`
9. `frontend/tests/polish.test.js`
10. `frontend/tests/live/polish-browser.mjs`
11. `docs/loop/reports/spl18-fix1.md`

Other dirty files, including the earlier worker's TextInput/backend/API/test changes and the orchestrator-owned ledger, worker log and briefs, were preserved. CodeGraph reported no available index, so ordinary source inspection was used; no index was created.

## Limits and cleanup

No packaged-app or native VoiceOver session. Native page legibility and fast-upload visibility remain manual QA; the duplicate source-open error remains can't-reproduce per L80, with its guard still passing. Linux items remain outside scope.

Scratch was confined to this worker's literal directory and removed after recording the evidence above:

```sh
rm -r /tmp/spl18-fix1-01a26827
```

Only this worker's finished hc program terminals were removed. Live harnesses closed their own browser/server processes and temporary data directories.
