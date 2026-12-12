# SPL-18 code — spl18-code

**PASS.** Implemented the macOS polish brief and L79/L80. All required gates pass. No existing test was weakened or removed. No commits, branches, remotes, Linear operations, credentials, or other agents were involved.

## Changes

- Both Rust and Python `/sql/find` return `total` and the selected cell's 1-based `ordinal`, ordered by row and then the request's column order. Rust counts cells and the prefix through the selected cell with an aggregate scan, without sorting the matches a second time. A missing match returns `total: 0` and `match: null`.
- Find reuses the existing `TextInput` and `Button` atoms. `TextInput` now supports an overlaid trailing slot; the counter sits inside the input rectangle, with text space reserved. Changed counts get one 140 ms vertical settle; reduced motion disables it. The existing row/column and no-match status messages remain available.
- Chart drafts use `quark.chart-drafts.v1`, the tester-pinned key, with the same App-owned localStorage load/persist/error pattern as dashboards. No new reactive store or dependency. Each View retains columns, chart, aggregate, roles, bar layout, time grain, formula and metric-card presentation. Resetting transient canvas state does not delete saved drafts; opening Chart restores current `ColumnInfo` objects. A missing saved column gives the normal empty state. Reset also invalidates pending chart responses.
- `formatCount` explicitly requests locale grouping, including exact digit strings through `BigInt`. App counts/ranges, pagination totals, row-scrollbar labels and the filter category count use it.
- The page input allows five mono digits plus stepper room. The existing BusyBar atom has a 3px line and keeps its reduced-motion behavior.
- The duplicate source-open error remains can't-reproduce, with its existing live guard green. No speculative error-path changes.

## Files changed by this worker

- `backend/app.py`
- `crates/quark-core/src/features/find/model.rs`
- `crates/quark-core/src/features/find/service.rs`
- `crates/quark-core/src/features/find/tests.rs` — retained the tester's red test; added the ignored timing probe.
- `frontend/src/App.svelte`
- `frontend/src/components/atoms/BusyBar.svelte`
- `frontend/src/components/atoms/RowScrollbar.svelte`
- `frontend/src/components/atoms/TextInput.svelte`
- `frontend/src/components/molecules/PaginationControl.svelte`
- `frontend/src/components/organisms/CellFinder.svelte`
- `frontend/src/components/organisms/FilterInspector.svelte`
- `frontend/src/lib/api.ts`
- `frontend/src/lib/chart-drafts.ts` — completed the tester's stub, including sibling validation.
- `frontend/src/lib/format.ts` — completed the tester's stub.
- `frontend/tests/polish.test.js` — retained all tester cases; added sibling round-trip and invalid-option coverage.
- `tests/test_backend.py` — added a shared Rust/Python total/ordinal parity test.
- `docs/loop/reports/spl18-code.md`

The pre-existing changes to `docs/loop/ledger.md`, `docs/loop/workers-log.md`, `frontend/package.json`, the task briefs/tester report, and the new live polish pass were preserved. This worker did not edit them.

## Validation

All cargo commands used rustup first on PATH and `CARGO_INCREMENTAL=0`. No release build.

| Command/check | Result |
| --- | --- |
| `docs/loop/gate.sh quick find_reports_the_match_ordinal_and_total` | PASS, including fmt, workspace clippy with warnings denied, 11 architecture checks, and the named Rust test. Rechecked after the final Rust edits. |
| `cd frontend && npm test` | PASS, 165 tests, including every original polish case and guard. |
| `cd frontend && npm run check` | PASS, zero errors/warnings. |
| `cargo build -p quark-core --bin quark-dev-server --locked` | PASS; live runs used this rebuilt binary. |
| `cd frontend && PLAYWRIGHT_MODULE="$PWD/node_modules/playwright/index.mjs" node tests/live/harness.mjs polish panels` | PASS: all 6 polish steps and all 3 existing panels steps. |
| `cargo test -p quark-core --locked` | PASS: 546 library tests plus 50 binary/integration tests; 18 ignored tests (17 existing performance tests and the explicit timing probe below). |
| `uv run pytest -q tests/test_backend.py -k find_cell` | PASS, 2 tests against Python. |
| `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py -k find_cell` | PASS, the same 2 tests against Rust. |
| Svelte autofixer on all 7 edited Svelte files | Zero issues. Suggestions concern existing effects/maps/actions and optional `bind:this` alternatives; no unrelated refactor. |
| `git diff --check` | PASS. |

An additional temporary real-App WebKit probe verified all draft siblings restore and remain saved after an actual card-alignment edit and another reload, and that a missing column gives “Choose a column.” It also asserted computed `animation-name: none` under reduced motion. Inspected screenshots at 1280×900 and 1024×768: the Find count sits inside the focused input and preserves the existing restrained visual system. The temporary script and screenshots were deleted after inspection.

## L80 Find count cost

Reproduce with:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
cargo test -p quark-core --locked find_count_cost_on_one_million_rows_ten_columns -- --ignored --nocapture
```

The ignored probe creates 1,000,000 rows × 10 VARCHAR columns, prepares the numbered table, then measures only the additional production `match_counts` query five times per term. Each column contains `needle` every 100,000 rows; the other cells contain a distinct column/row text with `cell`. Each run asserts both the total and selected ordinal.

| Term/density | Extra count samples (ms) | Median (ms) | Maximum (ms) |
| --- | --- | --- | --- |
| `needle`, 100 matching cells | 79.158, 141.405, 71.814, 58.594, 54.309 | 71.814 | 141.405 |
| `cell`, 9,999,900 matching cells | 136.724, 189.178, 169.960, 118.788, 213.946 | 169.960 | 213.946 |

**PASS against L80's approximate 300 ms debug allowance for the extra count.** These are local debug measurements of the added aggregate scan after numbering, not total request latency or a guarantee for other machines/data widths. The normal test suite leaves this probe ignored; it was explicitly executed and passed separately.

## Remaining manual QA and cleanup

Native packaged-app macOS upload visibility during a real fast upload, native page-10,000 legibility on macOS/Windows, and human judgment of the counter's animation remain manual QA. No artificial minimum upload duration was added. The duplicate error remains on the manual repro list per L80. Linux items remain outside this brief.

Scratch cleanup used these literal paths:

```sh
rm /tmp/spl18-code-01a2681b/inspect.mjs /tmp/spl18-code-01a2681b/finder-wide.png /tmp/spl18-code-01a2681b/finder-compact.png
rmdir /tmp/spl18-code-01a2681b
```

Only this worker's finished hc program terminals were removed. Live harnesses cleaned up their own browser/server processes and temporary data directories.
