# SPL-22 T4 code: deferred null fractions

Worker: `spl22-t4-code`. Brief: `docs/loop/briefs/spl22-t4-code.md`. Rulings: L83(b), L85 Q3, L95, L96. Baseline HEAD: `1fd2d12` (T3). Status: **PASS — implementation and required local gates; independent review pending.** No commit or push.

## Behavior

- Only deduped pages taking the cached rowid route can defer. A source of at most 100,000 rows stays inline. Larger sources first get an exact kept-row count; at most 100 kept rows still get inline exact fractions. Above both bounds, nullable source columns get JSON `null`, while proven NULL-free columns retain `0.0`. Counts and pagination stay exact.
- `POST /api/nodes/{node_id}/datasets/{dataset}/null-fractions` and `POST /api/nodes/{node_id}/sql/null-fractions` accept the page request and return JSON `{ columns, total_rows }`. They use the same request validation, target resolution, reader cancellation machinery, and 422/404 error ordering as pages. They measure exact fractions and replace pending stats under the page's existing cache key. Subsequent pages and repeated follow-ups read complete stats without another count query. A pending page finishing its count cannot overwrite an exact entry completed concurrently.
- Shared stats orchestration lives in `pages/service/stats.rs`, keeping `service.rs` at 229 lines, below the binding 250-line cap. SQL remains in `queries.rs`; route handlers remain thin.
- The frontend asks for fractions only when a page actually contains pending columns. It uses its existing SQL paging context, aborts the follow-up on effect cleanup, and checks request generation, node/query identity, and the fraction request key before merging by column name. Only pending fractions are filled; rows, counts, paging, SQL, and already measured fractions are preserved. Failures preserve pending values and use the existing request-error/Retry surface.
- `NullGauge` reuses its existing track/fill: a quiet, full-width pending fill settles to the measured width over 180 ms. It has an accessible pending label and a reduced-motion path. The columns menu reuses this atom for pending values; no component was added. Hide-by-null skips pending values even at threshold zero.
- Python production code is unchanged and always inline. Inline responses trigger no follow-up.

## Every fraction producer/reader audited

| Surface | Handling |
|---|---|
| Rust `shared/columns.rs::ColumnSummary` | `Option<f64>`; `None` serializes as JSON null. |
| Rust `pages/queries.rs::source_stats` / `summaries` | Exact source fractions are `Some(value)`. |
| Rust `pages/queries.rs::compute_stats` | Only `Some(0.0)` proves NULL-free; unknown fractions are measured. Exact results are `Some(value)`. |
| Rust `pages/queries.rs::pending_stats` | Exact count; copies source metadata, retains `Some(0.0)`, converts nullable columns to `None`. |
| Rust `pages/service/stats.rs` | Pages may reuse pending entries; follow-ups accept only complete entries and otherwise measure them. Preserves an exact entry against a later pending insertion. |
| Rust page/follow-up response models and stats cache | Carry/serialize/clone the option without numeric coercion; no other numeric `ColumnSummary.null_fraction` reader exists. |
| Frontend `types.ts::ColumnInfo` | `number \| null`; `NullFractionsResponse` shares that column contract. `ColumnStats.null_fraction` remains numeric because on-demand profiling is still exact. |
| Frontend `null-fractions.ts` | Explicit `=== null` pending check; paging-independent request key; stale-key rejection; merge by name; excludes null from threshold comparisons. |
| Frontend `App.svelte` | Starts, cancels/ignores, and merges the follow-up; hide-by-null calls the pending-safe helper. |
| Frontend `NullGauge.svelte` | Explicit pending state; no numeric pending label. |
| Frontend `ColumnHeaderCell.svelte` | Nullable `nullPercent`; pending-aware profile tooltip; passes the option to NullGauge. |
| Frontend `ColumnsMenuPopover.svelte` | Numeric formatting/warning only in the non-null branch; pending branch reuses NullGauge. |

The source scan found no additional production fraction readers needing changes. L96 authorizes the shared Rust type, frontend types/helper, and ColumnHeaderCell dependencies beyond the brief's shorthand file list.

## Before and after timings

Same 2M-row NULL fixture and debug test profile as the test worker: fresh `id >` filter, `price DESC`, 100-row page, one warm-up per width, seven interleaved samples per width, medians. Before numbers are the two recorded T3 runs in `spl22-t4-tests.md`; they were not rerun by reverting the shared worktree. After numbers below are this worker's `QUARK_PERF_WIDTH=all` run.

| Operation | Before 8 columns, ms | Before 52 columns, ms | Before ratio | After 8 columns, ms | After 52 columns, ms | After ratio |
|---|---:|---:|---:|---:|---:|---:|
| `sku` first page, about 2M kept | 132.0 / 112.0 | 268.5 / 258.0 | 2.03 / 2.30 | 102.60 | 117.60 | 1.146 |
| `grp` first page, 51 kept, inline | 76.9 / 75.6 | 102.7 / 101.0 | 1.34 / 1.34 | 113.38 | 139.03 | 1.226 |
| `sku` exact follow-up | unavailable (route absent) | unavailable | — | 72.35 | 201.02 | 2.779, recorded only |

Both after-page widths pass the 300 ms cap and 1.5× ratio. The separate all-width `QUARK_PERF_WIDTH=ratio` run measured `sku` at 101.66 → 118.39 ms, `grp` at 112.23 → 136.53 ms, and the follow-up at 71.25 → 197.68 ms.

The follow-up still grows with width, as the plan predicts. The first page removes that cost from the critical path. Small kept sets over large sources pay an extra count probe before measuring their inline fractions; the `grp` absolute increase above is real and is not claimed as an improvement. All required bounds still pass.

## Verification

All cargo commands used rustup first on PATH and `CARGO_INCREMENTAL=0`. No release build.

| Command/check | Result |
|---|---|
| `docs/loop/gate.sh quick deferred_fractions null_fractions deduped_view_with_nulls_costs_the_same_at_8_and_52_columns` | PASS, including final rerun: fmt, workspace/all-target clippy with warnings denied, 11 architecture tests, matching named tests. Width execution is separately verified below. |
| `cargo test -p quark-core --locked --test deferred_fractions` | Original 7 red/guard cases pass; full suite also passes both added guards, 9/9. |
| `cargo test -p quark-core --locked --lib -- null_fractions` | 4/4, including both follow-up routes and byte-equal error bodies. |
| `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1` | 8/8, 148.70 seconds. |
| `QUARK_PERF_WIDTH=all cargo test -p quark-core --locked --test perf_acceptance deduped_view_with_nulls_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1` | 1/1, 23.31 seconds; caps and ratios pass. |
| `cargo test -p quark-core --locked` | PASS: 639 passed, 21 ignored, zero failures, including 555 passing library tests. Ignored timing/release tests were not executed. |
| `cargo build -p quark-core --bin quark-dev-server --locked` then `QUARK_TEST_BACKEND=rust uv run pytest tests/test_backend.py -q` | PASS; final rebuilt binary: 125 passed, 21 skipped, 14.15 seconds. |
| `QUARK_TEST_BACKEND=python uv run pytest tests/test_backend.py -q` | PASS: 142 passed, 4 skipped, 15.34 seconds. Both backends retain the filtered/deduped inline metadata guard. |
| `uv run pytest tests/test_ci_supply_chain.py -q -k width` | 3 passed, 55 deselected. |
| `npm --prefix frontend test` | 173 passed, zero failed, including the 6 pending/merge/stale/hide tests. |
| `npm --prefix frontend run check` | Zero errors and warnings. |
| `npm --prefix frontend run build` | PASS; existing bundle-size warning. |
| Svelte autofixer on all four edited components | No issues. Suggestions concern existing actions/bindings/maps and normal asynchronous effect/API work; no unrelated refactor applied. |
| Mocked real-App browser check, screenshots inspected | PASS: light and dark header/menu pending fills settle to exact 25%; rows retained; hide-at-0 hides measured zero but retains pending; inline metadata makes zero follow-ups; no page errors. Normal duration 180 ms; reduced-motion computed duration 1 microsecond from the app-wide override. |
| `git diff --check` | PASS. |

The browser check used an existing cached Chromium executable because the repository Playwright package's matching browser binary was absent. No browser was installed. Its script, mock data, logs and screenshots were session scratch and removed after inspection; it did not use user data or a live backend.

The added backend tests cover a direct follow-up before any page (then repeated follow-up/page cache reuse), and a nullable source column whose retained rows resolve to exactly zero. The only change to an existing backend test file is an explicit `Ordering` import after stats orchestration moved out of the parent service; no test was weakened or deleted. Test-worker changes and parent-owned ledger/log files were preserved.

## Limits and handoff

These are local debug gates and mocked browser observations, not native Tauri or live end-to-end browser acceptance. The script `gate.sh full` was not requested/run; the brief's full core suite, both backend test files, frontend checks and width gates were run explicitly. No source cache format, Python production logic, T5 UX behavior, dependencies, git history, remotes, Linear or credentials were changed. Independent review is the next parent-owned step.
