# SPL-22 T4 review fixes

Worker: `spl22-t4-fix`. Brief: `docs/loop/briefs/spl22-t4-fix.md`; binding ruling: L97. **Status: PASS for all five fixes and required local gates; independent recheck pending.** No commit or push. Existing T4 work and parent-owned files were preserved.

## Changes

- **P1-1:** Every fresh `result` assignment (SQL execution, undo/redo, column mutation and cell edit) now records a snapshot of its actual SQL request and target node. The fraction follow-up sends that snapshot; the merge compares its key with the displayed result's request. Live controls are no longer its source of identity. Clearing the workspace also clears the request tag. Page promotion retains it. Node identity is included in the key.
- **P2-1:** A scalar `$derived` key describes the pending fraction request. The effect reads the request with `untrack`; promotion and row replacement leave its key unchanged, so they do not interrupt or restart the scan. A completed merge reads the newest page, preserving its rows.
- **P2-2:** The cached dedupe builder exposes the narrow kept-row query and its collision-safe position name. One aggregate gets `count(*)` and `min(position, 101)` over those rowids. The bounded list is converted to a comma-separated numeric string; it never holds more than 101 rowids. Above 100 rows, metadata stays pending. At 100 or fewer rows, fractions are measured by fetching those exact rowids from the projected source, without another dedupe. The bounded rowids are passed as `SELECT unnest([... ]::BIGINT[])`, preserving DuckDB's dynamic rowid filter. Empty results use an empty BIGINT rowid relation and retain exact zero fractions. The probe uses the builder's original filter parameters, even if the page is served from a saved result table.
- **P2-4:** The columns menu now keeps one `NullGauge` and wrapper across pending and measured states. The existing 180 ms transition and reduced-motion path are reused; no component or motion dependency was added. The fixed-width metadata slot accommodates the track and measured label.
- **P2-5:** Removed the unused frontend `getDatasetNullFractions` export. The tested dataset backend route remains.

## Test-first evidence

Each finding's regression was written and run before its production fix; no existing test was weakened or removed.

| Finding | Regression and observed RED | GREEN |
|---|---|---|
| P1-1 | Real App, stored deduped View, restore a Version with different controls while its join preview is held. The original follow-up is then released. Before the fix the old page never reaches the expected 25% (the different relation returns 90%). | Exactly one follow-up, body equals the displayed page's original request, 25% under the old headers while preview waits; failed preview also preserves 25%. |
| P2-1 | Real App crosses a page boundary with a held follow-up: **2 follow-ups instead of 1**. | One original follow-up fills the promoted page; promoted rows survive. |
| P2-2 | `kept_probe_bounds_rowids_but_counts_the_whole_relation` first fails to compile because `probe_kept_rows` does not exist. | Bound parameter cases 0, 100, 101 and 150,000 count exactly and produce a query returning precisely the first min(count, 101) numeric rowids. The query-producing contract was also observed RED against the intermediate raw-list implementation before the final fix. Existing exact-fraction integration tests remain green. |
| P2-4 | Real App retains a handle to the pending menu gauge: after measurement **isConnected is false**. | Same connected element with the 25% accessible label; normal transition is `0.18s, 0.18s`; reduced-motion duration is at most 1 ms. |
| P2-5 | Frontend module export test: `getDatasetNullFractions in api` is **true instead of false**. | SQL fraction function exists; dataset fraction export is absent. |

The real-App tests live in `frontend/tests/null-fractions-browser.mjs`, invoked by `npm --prefix frontend run test:null-fractions-browser`. They start Vite, mock every API and use an isolated browser context with synthetic localStorage. They neither contact a backend nor use user data. The test runner supports `PLAYWRIGHT_EXECUTABLE_PATH`; this machine used its existing cached Chromium 1217 executable, with no browser installation. A separate unit test covers target-node key separation. Settled menu screenshots were inspected in light and dark; no clipping was observed in the measured slot.

## Performance diagnosis

The first bounded-list implementation failed the full ratio gate: `grp` measured 85.11/193.18 ms, and both NULL fixture cases missed their 1.5x ratio. This was fixed before handoff. A direct DuckDB 1.5.4 probe using the same wide NULL fixture and threshold 1000 isolated literal-list transport: a literal `IN (...)` used a MARK join and took 44.50 ms for fractions; the same bounded rowids through `SELECT unnest([...])` used a SEMI join and took 5.91 ms (seven interleaved samples). The final helper returns a rowid relation. No thresholds or tests were weakened.

The corrected focused `QUARK_PERF_WIDTH=all` test passed all absolute and ratio caps: `sku` 97.99/126.43 ms, `grp` 78.18/102.38 ms and exact follow-up 70.91/197.08 ms at 8/52 columns. These are recorded independently from the final full ratio gate below.

## Timings

Same existing 2M-row NULL fixture and debug profile before and after: one warm-up per width, then seven interleaved narrow/wide samples, medians. Each page sample uses a fresh `id >` filter, `price DESC` and a 100-row page. The before run was taken live before this worker's backend edits (`QUARK_PERF_WIDTH=all`); the after run uses the required `QUARK_PERF_WIDTH=ratio` width gate. These modes select assertions, not different workloads.

| Operation | Before 8 cols, ms | Before 52 cols, ms | After 8 cols, ms | After 52 cols, ms | After 52/8 |
|---|---:|---:|---:|---:|---:|
| `sku` first page (~2M kept) | 100.90 | 117.10 | 85.60 | 105.22 | 1.229 |
| `grp` first page (51 kept, exact inline) | 112.69 | 136.20 | 78.02 | 102.42 | 1.313 |
| `sku` exact follow-up (recorded only) | 70.54 | 195.99 | 70.94 | 197.26 | 2.781 |

Both first-page ratios stay below 1.5 and the focused all-width run also proves the 300 ms caps. `grp` sheds about 34 ms at each width. The exact follow-up remains proportional to width, as expected; it is not claimed as faster.

## Verification

All cargo commands use rustup first on PATH and `CARGO_INCREMENTAL=0`. No release build.

| Check | Result |
|---|---|
| `docs/loop/gate.sh quick` | PASS: fmt, all-target workspace clippy with warnings denied, all 11 architecture checks. |
| `cargo test -p quark-core --locked --test deferred_fractions` | PASS, whole file: 9/9. |
| `cargo test -p quark-core --locked --lib kept_probe_bounds_rowids_but_counts_the_whole_relation` | PASS. |
| Focused library checks: `relation::builder::tests` and `features::pages` | PASS: 7/7 and 28/28. |
| `npm --prefix frontend test` | PASS: 174/174. |
| `npm --prefix frontend run check` | PASS: 0 errors, 0 warnings. |
| `npm --prefix frontend run test:null-fractions-browser` (cached Chromium executable override) | PASS: 4/4, including both motion preferences. |
| Svelte autofixer: App and columns menu | No issues after removing the obsolete menu warning selector; remaining suggestions concern existing bindings and normal asynchronous API/effect work. |
| `cargo build -p quark-core --bin quark-dev-server --locked` | PASS; rebuilt before Rust pytest. |
| `QUARK_TEST_BACKEND=rust uv run pytest tests/test_backend.py -q` | PASS: 125 passed, 21 skipped, 13.50 s. |
| `QUARK_TEST_BACKEND=python uv run pytest tests/test_backend.py -q` | PASS: 142 passed, 4 skipped, 13.80 s. |
| `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1` | PASS: 8/8, 137.36 s. |
| `git diff --check` | PASS. |

## Limits

Local debug gates and a mocked real-App Chromium check do not establish native Tauri or live browser acceptance. The full gate and release builds were not requested or run. Independent recheck remains parent-owned. No agents were started; no Linear, remotes, credentials or source data were touched. Session scratch is removed after extracting this report.
