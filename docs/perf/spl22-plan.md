# SPL-22: dedupe cost that grows with View width — baselines, causes, plan

spl22-analysis, 2026-12-12. Binding: L83. Precedents: L22, L24, L27.

## 1. Baselines

**Harness.** The new `perf_acceptance/spl22_baseline.rs` (`#[ignore]`, record-only) runs on the SPL-13 fixture: 2M rows, 8 columns or 52 (30 of them VARCHAR), read from the columnar cache. It adds a **NULL fixture**: the same columns, each NULL in about 1 row in 20, except `id` and `sku`. Each request is a fresh `id >` filter, `price DESC`, and a first page of 100 on `POST /sql`. Times are medians of 5 runs (3 on the generic path).

**Debug build.** DuckDB still runs at opt-level 3 (`[profile.dev.package.libduckdb-sys]`), so query times match release. No release build (fat LTO, 19 GiB free, L37). To rerun (about 4 min): `cargo test -p quark-core --test perf_acceptance spl22 -- --ignored --nocapture --test-threads 1`.

| ms, 8 → 52 columns | Route | Count + null fractions | Page |
|--|--|--|--|
| Plain View, dedupe `grp` / `sku` (SPL-13) | rowid | 36 → 37 / 59 → 64 | 72 → 87 (1.22×) / 105 → 124 (1.19×) |
| **1** Cell edit, dedupe `grp` / `sku` | generic | 209 → 1471 / 193 → 1430 | 419 → **2949 (7.0×)** / 429 → 2887 |
| **2** Six macro formulas, dedupe `grp` | generic | 216–279 → 1452–1587 | 423–571 → **2899–3162 (5.5–7.0×)** |
| `floor(price / 2)` (the `fdiv` body), `grp` / `sku` | rowid | 42 → 44 / 66 → 68 | 79 → 90 (1.14×) / 111 → 135 (1.22×) |
| **3** NULLs, dedupe `sku` / `grp` (51 kept) | rowid | 71 → 198 / 47 → 159 | 121 → **351 (2.9×)** / 94 → **306 (3.2×)** |
| Reference: no dedupe, filtered, no NULLs | — | 9 → 118 | 18 → 156 (8.5×) |

The deduped count alone stays at 36–104 ms at both widths. The whole width cost is in null fractions and row fetches. The issue's figures came from another machine (3.6 s and 271 ms); the ratios match.

## 2. Root causes

- **1. Cell edit (frontend, then backend).**
  - `App.svelte:2973` numbers the edited row by its displayed position.
  - `buildCellEditSql` (`mutation-sql.ts:156`) wraps the page's display SQL (filters, sorts and dedupe baked in, `pages/service.rs:186`) in `SELECT *, row_number() OVER () …`.
  - `projection.rs::row_wise` (`:119`, `:170`) rejects both the `*` and the `WINDOW`, so the builder takes the generic branch (`builder.rs:203-215`).
  - That branch runs two windows over every column, then measures nulls in every column, because it has no source facts (`pages/service.rs:134-161`).
- **2. Macros (backend).** `scalar_functions` (`projection.rs:179`) requires `function_type = 'scalar'`. DuckDB's built-in macros report `macro`, so the View takes the same generic path.
- **3. NULLs (backend).** The null fractions (`queries.rs:56`) and the 100-row late fetch (`builder/dedupe.rs:17`) both read payload `WHERE rowid IN (<kept>)`.
  - DuckDB passes the kept rowids to the scan as an exact IN filter only while there are at most `dynamic_or_filter_threshold` = **50** of them (`physical_hash_join.cpp:716`). Above that it sends only a range and a Bloom filter, so the scan reads every payload column across the table.
  - EXPLAIN ANALYZE at 52 columns: 51 kept rows → 4,245 rows leave the scan, 0.80 s of CPU. 50 kept rows → exact IN list, 0.00 s.
  - Pages have 100 rows, so every rowid-route fetch pays this too: +14–27 ms without NULLs, 66 → 179 ms with them.
  - Engines lock their configuration (`dirs.rs:115`, SEC-6), so the threshold must be set at open.
  - The frontend reads the fractions in `ColumnHeaderCell.svelte:54`, `ColumnsMenuPopover.svelte:311` and hide-by-null (`App.svelte:2612`).

## 3. Options

### Case 1: there is a stable source position

For a row-wise, filter-free chain over a cached dataset, `row_number() OVER ()` equals the cache's `rowid + 1`:
- The cache is written once, in file order, and never updated (`columnar.rs:203`, insertion order preserved), so its rowids are dense.
- DuckDB's streaming window is `FIXED_ORDER` and not parallel (`physical_streaming_window.hpp:44`, `physical_operator.hpp:106`), so it numbers rows in scan order.
- SPL-13 already relies on this: `dedupe_parity.rs` at 2M rows, and pytest `…_first_row_over_every_row` for an edited row.

The number is taken over the edit's own input, so later sorts, filters, formulas and edits can't move it, and a replayed version hits the same row. Only a changed source file breaks it, and nothing position-based survives that.

Rejected:
- `rowid` in the View SQL: datasets are VIEWs, live files have no rowid, and Python has no cache.
- A numbered copy, as Find uses: its cost grows with width.

| Option | Covers | Risk |
|--|--|--|
| **1A Classifier**: accept a plain `*` at subquery levels, and `row_number() OVER ()` (no partition, order or filter) over a row-wise, filter-free chain, rewritten to `rowid + 1`. Backend only, about 40 lines. | Edits made with no control active, anything stacked on them, Views already saved | Low: the same equivalence SPL-13 relies on |
| **1B Source-position edits**: the page returns `rowid + 1` per row; the edit wraps the control-free SQL (`sqlBase`) and keeps controls live instead of baking them in | Edits made under a control too. Those bake WHERE, QUALIFY or ORDER BY today, so the View stays generic. | Medium: a UX change, and backend plus frontend work |

**Python parity:** Python has no cell-edit code. It runs the same SQL on the live file, numbering rows in file order. 1A changes Rust's plan, not its results, and the shared pytest holds it to that. 1B needs positions Python doesn't send, so on Python the frontend keeps today's flow.

### Case 2: the six macros are scalar and deterministic

Bodies from `default_functions.cpp`:

| Macro | Body |
|--|--|
| `nullif` | `CASE WHEN a = b THEN NULL ELSE a END` |
| `date_add` | `d + i` |
| `split_part` | `coalesce(string_split(s, d)[p], '')` if all args are non-NULL |
| `fdiv` | `floor(x / y)` |
| `fmod` | `x - y * floor(x / y)` |
| `list_append` | `list_concat(l, list_value(e))` |

A blanket rule for internal macros would be wrong: `geomean` and `weighted_avg` aggregate, `generate_subscripts` unnests, `ago` reads `current_timestamp`, and `get_block_size` runs a subquery.

- **2A (recommended):** accept these six names when every `duckdb_functions()` row for the name is an `internal` macro whose `macro_definition` matches a pinned text. It fails closed on a DuckDB upgrade or a same-named macro in an attached database. About 15 lines.
- **2B:** classify macro bodies recursively. It takes more code and only pays off if more macros are wanted.
- **Expected result:** the `floor(price / 2)` row above, 90 ms (1.14×).

### Case 3: no exact width-independent cost exists in general

A fraction is |K ∩ NULL(c)| / |K|. The kept set K changes with every filter, key and sort, so an exact answer must read each nullable column for every kept row: O(W·|K|). The table below was re-timed on the app's own cache files outside the locked engine (8 → 52 columns, NULLs):

| Option | Effect | Exact |
|--|--|--|
| **3a** `dynamic_or_filter_threshold = 1000` (= `MAX_PAGE_SIZE`) in `duckdb_config()` | Fetch 38 → 55 ms (was 47 → 140). Null fractions over 51 kept rows 41 → 47 (was 43 → 145). A 1000-key join elsewhere goes 5.2 → 6.4 ms. | yes |
| **3b** Follow-up stats request (L83(b)) when K is large | The page keeps only count and fetch. The follow-up costs 66 → 193 ms on a unique key and is cached for later pages. | pending, then exact |
| 3C Per-row null bitmask written at import | 142 → 85 ms (the count alone is 55). Still O(W), changes the cache format, and doesn't cover formula columns. Rejected. | yes |

**Recommended: 3a + 3b.** Keep fractions inline and exact when at most 100 rows are kept or the target has at most 100,000 rows. Otherwise send `null_fraction: null` and fill it from the follow-up. The bound keeps pytest `test_filtered_deduped_query_metadata_and_stats_share_rows` green: it asserts an inline fraction on a 1-row deduped page over NULLs, whether or not the cache is ready when it runs. Predicted page: 107 → 125 ms (1.2×), down from 121 → 351.

## 4. Tasks, in order

Run the full gate at the baseline, after T3 and at the end. The route tests below run on every CI `cargo test`. Timing is Q1.

1. **T1 (case 2): allowlist the six macros (2A).** In `projection.rs`. Red tests:
   - Each macro's formula View takes the rowid route (`filtered(..).sql` contains `WHERE rowid IN (`) and returns the numbering path's rows. Use an in-memory engine with an attached `cache_<hash>` (pattern: `tests/sort_stats.rs`) and number with a no-op `LIMIT` (pattern: `dedupe_parity.rs`).
   - `geomean`, `generate_subscripts`, `ago` and a same-named macro in an attached catalog stay generic.
   - A perf width case: at most 1.5× and 300 ms.
   - A 2M parity case.
2. **T2 (case 1): cell-edit numbering is the source position (1A).** Split `projection.rs` (250-line cap). A `*` level must not add `rowid` again. Red tests:
   - Route: an edit, two stacked edits, edit then formula, formula then edit.
   - Deduped pages equal the numbering path, including an edited row that wins its group.
   - These stay generic: numbering over WHERE, ORDER BY, LIMIT, GROUP BY or DISTINCT; `OVER (ORDER BY …)` and `OVER (PARTITION BY …)`; `rank() OVER ()`; `count(*) OVER ()`.
   - A perf width case and a 2M parity case. The existing pytest stays green on both backends.
3. **T3 (3a): one setting in `dirs.rs::duckdb_config`.** Red tests:
   - Node, mount, join and import connections report a threshold of 1000 after lockdown.
   - Perf: the NULL-fixture fetch stays within 1.5×, and the SPL-13 cases and the spec §9 caps still pass.
4. **T4 (3b): deferred fractions.** Backend: `pages/{service,queries,model}.rs` and a follow-up route for dataset and `/sql`. Frontend: `api.ts`, `App.svelte`, NullGauge and ColumnsMenuPopover pending states. Python is unchanged and always inline. Red tests:
   - More than 100 kept rows over cached NULLs gives `null` for nullable columns, 0.0 for NULL-free ones, and the exact total.
   - The follow-up matches the inline result, and the next page reads it from the stats cache.
   - Up to 100 kept rows stays inline.
   - The follow-up route returns 422 for a bad request, as the page route does.
   - Frontend: a follow-up merges into the page, a stale one is dropped, and hide-by-null skips pending columns.
   - Perf: `deduped_view_with_nulls_…` on `sku` and `grp`, at most 1.5× and 300 ms, with the follow-up's time recorded.
5. **T5 (case 1, 1B):** only if Q2 says yes.

**Still width-dependent after T1–T4:** Views that aren't row-wise (L27), edits made under a control (unless T5), the follow-up itself, and 1000-row pages.

## 5. Questions

- **Q1.** Should CI run the dedupe width cases on macOS only? They would run in debug, enforce the 52/8 ratio only, and take about 2 minutes. My default: yes, behind an environment switch in the harness.
- **Q2.** May an edit made under filters, sorts or dedupe keep those controls live and target the row by source position (T5)? The chips would stay after the edit. Without it, such Views stay at about 2.9 s at 52 columns. L83(a) leans yes, but it is a UX change.
- **Q3.** Is the pending bound in T4 right: inline when at most 100 rows are kept or the target has at most 100,000 rows? Should undeduped filtered pages (18 → 156 ms) get the same deferral? My default: no, log it as a lead for SPL-24, as L22 did.
- **Q4.** Is a threshold of 1000 acceptable on every Quark DuckDB connection, joins included? My default: yes.

**Uncommitted:**
- `spl22_baseline.rs`, with the NULL fixture and an EXPLAIN diagnostic.
- `mod spl22_baseline;` in `main.rs`.
- `Source.columns` made `pub(super)` in `dedupe.rs`.

fmt, clippy and the architecture test all pass. The T1 tests worker can keep these or drop them.
