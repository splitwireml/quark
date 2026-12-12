# SPL-22 T4 review: deferred null fractions

Worker `spl22-t4-review`. Brief: `docs/loop/briefs/spl22-t4-review.md`. Scope: the uncommitted diff outside `docs/loop`, backend and frontend. Read-only; nothing in the repo was changed except this file.

**Verdict: `fix`.** One P1: the frontend can merge fractions measured for a different query into the page on screen. That breaks the rule in L83 that the page must never show a wrong fraction. The backend is correct, and every gate is green.

## Gate (run by this reviewer)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick deferred_fractions null_fractions deduped_view_with_nulls_costs_the_same_at_8_and_52_columns` | GATE PASSED |
| `cargo test -p quark-core --locked --test deferred_fractions` | 9/9 (see P2-3: the quick filter runs only 1 of these 9) |
| `npm --prefix frontend test` | 173/173 |
| `QUARK_PERF_WIDTH=ratio cargo test … the_same_at_8_and_52_columns -- --test-threads 1` | 8/8, 146 s. `deduped first page` 114.8 ms ≤ 158.1; `/sql, dedupe on sku: first page` 109.3 ≤ 148.8 |
| `QUARK_TEST_BACKEND=rust uv run pytest tests/test_backend.py -q` (fresh dev-server build) | 125 passed, 21 skipped |
| `QUARK_TEST_BACKEND=python uv run pytest tests/test_backend.py -q` | 142 passed, 4 skipped |

## Findings

### P1-1. Fractions for one query can be merged into another query's page

`App.svelte:2712-2729` builds the follow-up body from the **live** controls (`prefetchContext()`: `sqlBase`, `filters`, `sorts`, `dedupeColumns`, node), and pairs it with whatever `result` is on screen. It assumes that the two always describe the same query. They don't: some paths change the controls first, then `await` something, and only then reach `runSql`, which bumps `requestId` and sets `loadingData`. While that `await` is pending, `result` is still the old page, `loadingData` is false, `generation === requestId`, and `context.key === now.key`, because both were computed after the controls changed. Every guard passes, and `mergeNullFractions` fills the old page's pending columns by name with fractions from the new query.

That path is `replayVersionSnapshot` → `replayStored` (`App.svelte:1899-1911`, `1878-1891`). It sets `filters`, `sorts` and `dedupeColumns`, then waits on `await api.previewJoinWorkspace(join)` before calling `runSql`. `openDataset` (`2236-2270`) reaches it too, after `resetSql` has also switched `sql` to the new View's version through `activeVersion`.

**Failing input.**
1. Open View A over a source of more than 100,000 rows and dedupe on `sku`. Columns `n`… show pending fills, and the follow-up is in flight. On large data it takes seconds; at 52 columns over 2M rows it takes about 200 ms. Columns also stay pending after a failed follow-up.
2. Before it lands, restore a Version of a join View whose controls differ, for example no dedupe (Versions panel), or open a sibling join View over the same source.
3. Svelte cleans up the effect and re-runs it. The old page is still pending, so a new follow-up goes out with `{sql: A's sqlBase (restore) or the new View's version SQL (openDataset), filters/sorts/dedupe: the new controls}`.
4. If it returns before `previewJoinWorkspace` resolves, A's page shows, under its headers and in the columns menu, exact fractions of a **different relation** (for example the undeduped whole table). They stay until the join page replaces `result`, or permanently if the replay then fails (`replayStored` returns false and `restoreVersion` puts the controls back, but not the merged columns).

**Fix (small).** Record the request that produced `result` wherever `result` is assigned from a fresh query (`runSql`, undo/redo at `1696-1708`, the mutation paths at `1270-1290` and `2995-3010`), for example `resultRequest = { targetNodeId, sql: source, filters, sorts, dedupe_columns }`. Have the effect send exactly that body, and merge only if `nullFractionsKey(resultRequest)` still equals the key that was asked. `mergeNullFractions(…, askedKey, currentKey)` already supports this; only the source of `currentKey` changes. Setting `loadingData = true` before the join `await` would close this one path, but not the class of bug. Add a frontend test only if the request tagging moves into `null-fractions.ts`.

### P2-1. Every `result` change aborts and restarts the follow-up

The effect reads `result`, so it re-runs on every `promotePage` (`2694`: each page boundary crossed while scrolling), every cell edit and every merge. Each re-run aborts the in-flight follow-up. `Reader::run` then interrupts the DuckDB query, and a new full-width scan starts. While someone scrolls through a big deduped View, the fractions can stay pending until they stop, and the engine rescans for each page crossed. The merge already reads the newest `result`, so the restart isn't needed. Key the effect on `pending && nullFractionsKey(…)` (a `$derived` string), and `untrack` `result` inside it.

### P2-2. The count probe can be folded into one query (measured)

Today a deduped page over a source of more than 100,000 rows runs `SELECT count(*) FROM relation`. With at most 100 kept rows, it then runs `compute_stats`, which repeats the whole dedupe. That second dedupe pass is the `grp` regression in the code report (76.9 → 113.4 ms at 8 columns, 102.7 → 139.0 ms at 52, so about +36 ms).

I measured with DuckDB 1.5.4 (the same version as `Cargo.lock`), using a 2M-row, 52-column table with 5% NULLs. The relation SQL is copied from `builder/dedupe.rs::cached` (`id > 10`, `price DESC`). Medians of 7.

| Query | `grp` (51 kept), ms | `sku` (~2M kept), ms |
|--|--:|--:|
| Probe today: `count(*) FROM relation` | 42.7 | 48.9 |
| `compute_stats` today (`count(*)` + 50 `avg` over the relation) | 47.1 | 79.3 |
| **Folded:** `count(*), min(pos, 101) FROM relation` | 42.6 | 52.0 |
| Folded over the kept rowids alone: `count(*), min(pos, 101) FROM (kept)` | 40.7 | 29.6 |
| Fractions for ≤100 rowids: `avg… FROM source WHERE rowid IN (list)` | 5.7 | — |

`min(pos, 101)` returns at most 101 rowids, so its memory is bounded. When `count ≤ 100`, those rowids are the whole kept set. Their fractions then come from the source by rowid in about 6 ms, with no second dedupe.

- **Saves:** about 41 ms on a small-kept page (90 → 48 ms; the `grp` regression disappears). If the probe reads `kept` rather than `fetch(kept)`, it also saves about 19 ms on every pending page (`sku` 48.9 → 29.6), because it skips the rowid semi-join.
- **Costs:** the stats code needs the position column name and a way to fetch fractions by rowid. That means a `fetch(rows)` helper exposed from `builder/dedupe.rs`, about 20 lines, plus a branch in `stats::load`. Avoid `count(*) OVER ()` with `LIMIT 101` (223 ms on `grp`) and an unbounded `list(pos)`, whose memory grows with the kept rows.

Both widths are within their caps today, so this is P2. It is worth doing, because small-kept pages are the common interactive case.

### P2-3. The quick-gate filter `deferred_fractions` runs 1 of the 9 tests in that file

`gate.sh quick` filters by test **name**. Only `follow_up_fills_the_deferred_fractions_exactly` contains `deferred_fractions`. The other eight tests, including `pending_source_nulls_can_resolve_to_zero_for_the_kept_rows`, `deduped_page_over_100_kept_rows_defers_nullable_fractions` and the inline guards, run only through `cargo test --test deferred_fractions`. That passes (9/9), but the gate list as written doesn't prove it. Add filters such as `defers_nullable`, `stays_inline`, `follow_up_` and `pending_source_nulls`, or have the gate run the binary.

### P2-4. The columns menu swaps the gauge for text instead of letting it settle

`ColumnsMenuPopover.svelte:312-316`: the pending state is a `NullGauge`, and the measured state is a `<small>` percentage, in separate `{#if}` branches. When the follow-up lands, the gauge disappears and text appears in its place. Nothing settles in place, unlike the header (`ColumnHeaderCell.svelte:150/153` keeps one `NullGauge` across both states). That falls short of the L95 and CLAUDE.md rule about transforming in place. Either render the menu's value through the same element in both states, or accept the swap for this dense list and record that in the ledger.

### P2-5. `api.getDatasetNullFractions` is never called

`api.ts:86`: the frontend pages only through `/sql`, so only `getSqlNullFractions` is used. Delete the export. Keep the dataset route, because it has tests and mirrors the page route.

## Checks with no finding

**Backend correctness.**
- *Cache keys.* `run_null_fractions` builds the same key as `run_page`. For a deduped request on the rowid route, the parameters are `built.params`; otherwise they are `lead + built.params`. Pages served from a saved result table count from that table, but they still key on `built.relation`, so a follow-up for one target can't fill another target's entry. The source entry is keyed on `rowid_table`. For `/sql`, that is either the raw cache table (only `SELECT * FROM view`, so the dataset's columns) or the projected subquery text, so two different column sets never share it.
- *Concurrent pages.* The pending insert in `stats.rs:65-76` checks for an exact entry and inserts under one lock guard, so a pending page can't overwrite a finished follow-up. A follow-up ignores a pending entry and always writes an exact one. Interrupted follow-ups write nothing.
- *Nullable in the source, no NULLs in the kept rows.* Such a column stays pending, then resolves to exact `0.0`, as `pending_source_nulls_can_resolve_to_zero_for_the_kept_rows` tests. The only columns kept at `0.0` are those whose projected source has no NULLs (`Some(0.0)`), and kept rows are a subset of that source, so the `0.0` is exact.
- *Formula columns.* For a `/sql` formula, the rowid table is the projected subquery, so `source_stats` measures the formula's own NULLs. The formula width cases pass.
- *Python.* Unchanged and always inline, with numeric fractions. The frontend fires nothing when no column is pending. Both pytest runs are green.

**Every reader of `null_fraction` (L96).**

| Reader | Handles `None`/`null`? |
|--|--|
| `shared/columns.rs` `ColumnSummary` | `Option<f64>`, serialised as JSON `null` |
| `pages/queries.rs` `source_stats`, `compute_stats`, `summaries`, `pending_stats` | Yes; only `Some(0.0)` proves a column NULL-free |
| `pages/service/stats.rs` | Yes; follow-ups never return a pending entry |
| `runtime/cache/stats.rs` | Clones the entry, no arithmetic |
| `joins/service.rs::rows_of` | Reads only `total_rows`, which is exact in pending entries |
| Arrow page metadata (`encode_page`, then `table-rows.ts` `JSON.parse`) | `null` passes through |
| `relation/profile/*` (`/stats` on-demand profile), frontend `ColumnStats` | A separate, always-exact value; not affected |
| `types.ts` `ColumnInfo` | `number \| null`; `svelte-check` reports 0 errors, so every typed reader compiles |
| `App.svelte` hide-by-null | `columnsAtNullFraction` skips `null` (`null >= 0` would be true in JS) |
| `NullGauge`, `ColumnHeaderCell` (`nullPercent`, tooltip), `ColumnsMenuPopover` | Each has an explicit `=== null` branch |
| Exports, charts/visualize, dashboards, sorting by null fraction | None reads `null_fraction` (searched `frontend/src` and `crates`; no sort by null fraction exists) |
| Python `backend/app.py:845` | Always a number |

**Route.** Both routes are merged into the same `pages::routes()` router behind `guarded(…)`, so they get the same auth and Host checks as the page route. They run `validate()` before resolving the reader, which gives the same 422/404 order; the tests check the error bodies byte for byte. The JSON body is read by `ApiJson`, and the query runs through `Reader::run`, which interrupts it when the client leaves. A follow-up costs no more than a page did before T4, so it adds no new threat in `threat-model.md`. SEC-8 and SEC-9 are unchanged.

**Frontend design.** Atomic Design holds: the `NullGauge` atom is reused and no component is new. The motion is one 180 ms ease-out on width and opacity, with a `prefers-reduced-motion` override. The pending state sits in place in the header. It uses theme variables (`--glyph` and `--action`), so it works in both light and dark; I didn't recheck them visually. The code worker's mocked browser check covered both themes. Side effect: the width transition now also animates the gauge on any filter change. That stays within "one short transition".

## Handoff

Fix P1-1 before committing. P2-1 and P2-2 are cheap and worth doing in the same round. P2-3 is the orchestrator's gate list. P2-4 and P2-5 are optional. Scratch files (`probe.py`, gate logs) are in the session scratchpad and will be removed.
