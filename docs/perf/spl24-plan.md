# SPL-24: desktop core efficiency: baselines, causes, plan

spl24-analysis, 2026-12-12. Binding: L104. Precedents: L22, L27, L53, L83, L85 Q3, L94.

## 1. Baselines

**Reference machine (L104).** Apple M4, 10 cores (4 performance, 6 efficiency), 16 GB, macOS 27.0.1. "Idle" means only background apps were running, about 0.6 of a core; after each build I waited for Spotlight to finish. DuckDB is 1.5.4 (`libduckdb-sys` 1.10504.0). The what-if queries below ran on the app's own cache files, using the `.venv`'s DuckDB 1.5.4.

**Build.** I used `[profile.perf]` as L104 gives it, plus **`strip = false`**. That is a deviation: release strips symbols, and `sample` needs them.
- `cargo test --profile perf -p quark-core --test perf_acceptance --no-run` took 3 min 47 s.
- `cargo build --profile perf -p quark-core --bin quark-dev-server` took 11 s; I used it for the memory and wide-sheet runs.
- Run from `crates/quark-core`: `../../target/perf/deps/perf_acceptance-* --ignored --nocapture --test-threads=1 <cases>`.

Each figure is the median of 3 idle runs, and each run is already a median inside the harness. Disk: 16 GiB free before, 13 GiB at the lowest, 16 GiB after cleanup.

**Every spec §9 case and every reshape step passes here.** "Cap use" is the time divided by the cap. "Container" is the container's time divided by this Mac's.

| Case | This Mac (ms) | Cap (ms) | Cap use | Container |
|--|--|--|--|--|
| Stats | 104.8 | 300 | 0.35 | 3.2× |
| CSV export, 2M rows | 2,391 | 5,000 | 0.48 | 3.9× |
| XLSX export, 1M rows | 5,011 | 15,000 | 0.33 | 3.0× |
| Workbook confirm, 100,000 × 10 | 1,795 | 3,000 | 0.60 | 2.6× |
| Histogram chart / box chart | 106.9 / 55.5 | 500 / 800 | 0.21 / 0.07 | 3.8× / 6.7× |
| Bar / line / metric / scatter chart | 4.0 / 16.1 / 1.6 / 18.4 | 500–800 | ≤ 0.03 | 5–10× |
| Category values / find next / join preview / page during export | 2.7 / 7.3 / 44.3 / 1.7 | 150 / 200 / 1,000 / 60 | ≤ 0.05 | 5–8× |
| Reshape: first page, qty > 10, live CSV | 379 | 750 | 0.51 | 5.8× |
| Reshape: **deep page, qty > 10** | **50.0** | 60 | **0.83** | 5.8× |
| Reshape: sorted page at offset 0 / 500k / 1M | 2.17 / 1.75 / 1.63 | 5 | ≤ 0.43 | 5.6× |
| Reshape, recorded: import done / sort, first request / sort, second request / sorted result ready | 625 / 19.1 / ≈6 / 219 | – | – | 4.7–14× |

**The reshape misses were the machine.** The container ran e8f76df, and I built that same commit here in the same profile. It passes everything too.

| ms | e8f76df here (2 runs) | HEAD here | Container (e8f76df) |
|--|--|--|--|
| First page, live CSV | 530 / 592 | 379 | 2,200 |
| Deep page, qty > 10 | 57.8 / 57.7 (0.96 of cap) | 50.0 | 289.7 |
| Sorted page, offset 0 | 1.66 / 1.76 | 2.17 | 12.07 |
| Stats / CSV / XLSX | 99 / 2,437 / 5,065 | 105 / 2,391 / 5,011 | 338 / 9,294 / 14,898 |
| Workbook confirm | 1,438 / 1,453 | **1,795 (+24 %)** | 4,693 |

On identical code the container is 3.0–3.9× slower on CSV, XLSX, workbook confirm, stats and the live first page, and 5.0–7.1× slower on the cached deep and sorted pages. Since the exit the reshape pages have got faster, and SPL-23 made workbook confirm slower (R6).

**Leads.** All of these come from `QUARK_PERF_WIDTH=all`, on the SPL-21 and SPL-22 width fixtures (2M rows, 8 or 52 columns).

| 8 → 52 columns, ms | Offset 0 | Offset 1M |
|--|--|--|
| Plain sort on `grp` (ties), dataset route, today | 11.5 → 111.4 (9.7×) | 34.4 → 127.8 (3.7×) |
| The same on `/sql`, today | 12.0 → 109.0 (9.1×) | 34.8 → 127.8 (3.7×) |
| Before SPL-21 | 15.2 → 159.5 (10.5×) | 62.5 → 468.8 (7.5×) |
| Uncached SQL View, all columns tied (L27) | 19.5 → 199.1 (10.2×) | 103.6 → 553.2 |
| Grouped SQL View | 239 → 2,560 (10.7×) | 346 → 3,087 |
| SPL-22 case 3, no dedupe: stats / page, no NULLs | 9.1 → 99.9 / 14.3 → 115.2 | – |
| SPL-22 case 3, no dedupe: stats / page, with NULLs | 13.5 → 130.6 / 19.5 → 160.5 | – |

These are what-if queries on the width fixtures' cache files, with a fresh `id > ?` filter each time. "NULLs" means the SPL-22 fixture, where every column except `id` and `sku` is NULL in about 1 row in 20.

| ms | 8 | 52 | 8, NULLs | 52, NULLs |
|--|--|--|--|--|
| Count plus every column's null fraction (today) | 8.5 | 101.8 | 13.8 | 167.7 |
| Count alone | 0.4 | 0.5 | 0.4 | 0.6 |
| Sorted first page, rowid fetch | 1.7 | 3.2 | 2.5 | 5.9 |
| Unsorted page at offset 1M, today | 19.8 | 264.2 | 23.4 | 274.0 |
| The same page by late rowid fetch | 1.0 | 2.9 | 1.1 | 3.1 |

## 2. Root causes

- **R1. Undeduped pages measure nulls in every column.**
  - `pages/service/stats.rs:38-41` builds `source` (the cached `source_stats`, computed once per engine) only for deduped requests.
  - Without a source, `compute_stats` (`queries.rs:88`) averages `CASE WHEN c IS NULL` over every column: 8.5 → 101.8 ms at 8 → 52 columns.
  - This accounts for almost all of the plain-sort width cost and of SPL-22 case 3's undeduped rows.
- **R2. Unsorted filtered pages read every column up to the offset.**
  - `target.rs:68` gives a `rowid_table` only when the request dedupes or sorts.
  - `builder.rs:180` sends every other request down the plain path, so `fetch_page` (`queries.rs:167`) runs `… LIMIT ? OFFSET ?`.
  - DuckDB plans that as a `STREAMING_LIMIT`: one thread reads all columns of the first 1,001,684 matching rows.
  - That is 39.0 ms of the 50 ms deep-page step. The late fetch, `WHERE rowid IN (SELECT rowid … WHERE <filters> LIMIT ? OFFSET ?) ORDER BY rowid`, returns the same 100 rows in 2.2 ms.
- **R3. Three quantile states for each numeric column.** `relation/profile/numeric.rs:29-30` and `charts/box_plot.rs:64-65` call `quantile_cont` three times.
  - Stats aggregate: 97 ms today, 67 ms with one `quantile_cont(x, [0.25, 0.5, 0.75])`, 6 ms with no quantiles at all.
  - Box chart SQL: 53.6 → 42.1 ms.
  - The values match to the last digit. The histogram chart reuses this profile through the `"stats"` response cache, so it gains the same.
- **R4. CSV export time is Rust encoding.** A `sample` of the writer thread:

  | Share | Where the time goes |
  |--|--|
  | 54 % | building a `Vec<Option<String>>` per row (`export_cell`, `csv_text`) |
  | 18 % | `csv_line`, which makes a new String per line |
  | 13 % | write syscalls through an 8 KiB `BufWriter` (`exports/service.rs:139`) |
  | 8.5 % | DuckDB's Arrow stream |

  - malloc and free account for about a quarter of leaf samples.
  - `python_float_repr` goes through `format!("{x:e}")`.
  - Streaming did bound memory: peak RSS rises 0.26 GB over 2M rows.
- **R5. XLSX export time is deflate and cell XML, not memory.**
  - `exports/xlsx.rs:97-105` writes constant-memory sheets and saves them at the default zip level, 6.
  - Time: 61 % in `save_to_writer` (zlib-rs `longest_match`), 31 % writing cell XML, 2.4 % in DuckDB.
  - Peak RSS rises only 0.1 GB, so the writer does not hold the workbook in memory.
  - The sheet is 508.5 MB of XML, stored as 82.8 MB. Re-deflating it with zlib 1.2.12:

    | Level | Time | Size |
    |--|--|--|
    | 6 | 5.21 s | 83.2 MB |
    | 3 | 2.22 s | 92.9 MB |
    | 1 | 1.47 s | 105.1 MB |
- **R6. Workbook confirm, 100,000 × 10 (`sample`).**

  | Share | Step |
  |--|--|
  | 49 % | staging (`runtime/cache/workbook.rs::stage_sheet_within`) |
  | ↳ 19 % | SEC-3 pre-scan (`workbook/check.rs`, quick-xml over each part) |
  | ↳ 20 % | calamine's parse |
  | ↳ 10 % | cell text and the appender |
  | 41 % | `measure` (`workbook_import.rs:110-150`) |
  | 10 % | typed CTAS, DROP and CHECKPOINT |

  - The pre-scan (4be5c04) is about the size of the +0.35 s since e8f76df.
  - `measure` is slow because every failed `TRY_CAST` to DATE or TIMESTAMP formats an error message. Over 500k text cells: DOUBLE 10.8 ms, DATE 34 ms, TIMESTAMP 42 ms.
  - `column_expression` reads the DATE and TIMESTAMP ratios only when the numeric ratio is below 0.9, which is Python's order (`app.py:491-505`).
  - Replayed on the stage table: 722 ms today, 425 ms if DATE and TIMESTAMP run only on columns that fail the numeric test.
- **R7. Wide sheets: binding, a memory ceiling, and retention.** One-row sparse sheets (a value in A1 and in the last column), one fresh server per width:

  | Columns | Result | Time | Peak RSS | Footprint after |
  |--|--|--|--|--|
  | 1,024 | 200 | 1.00 s | 740 MB | 297 MB |
  | 2,048 | 200 | 1.88 s | 1,097 MB | 590 MB |
  | 4,096 | 200 | 3.74 s | 1,668 MB | 1,023 MB |
  | 8,182 | 400, out of memory | 7.67 s | 1,902 MB | – |
  | 16,384 | 400, out of memory | 1.83 s | 1,832 MB | – |

  - **Time: DuckDB binds `measure`'s SQL.**
    - 3,401 of the 3,471 `import_workbook` samples are in `prepare`, mostly in `BindAggregate`'s expression map. (Under `sample` this confirm took 43 s and the client got no response; the shares come from that run.)
    - A batch of 64 columns holds 512 aggregates, mostly argument-free `COUNT(*) FILTER`, and binding cost grows with the square of the batch.
    - Replayed at 4,096 columns: 3.35 s with 64 columns per batch, 1.56 s with 16, and 1.64 s with 64 when each count takes an argument. All three give identical results.
  - **Memory.**
    - The 1 GiB `memory_limit` (`workbook_import.rs:68`, L53) is below what DuckDB itself needs.
    - A plain `CREATE TABLE … AS SELECT` of 16,384 VARCHAR columns × 1 row fails at 1 GiB even outside Quark. At 8,192 it succeeds, using 1.5 GB of RSS.
  - **Retention (N5).**
    - `mount/workbook.rs:68` copies every sheet into the node's in-memory database. That costs about 0.25 MB per column, however many rows there are.
    - After the node is deleted, macOS keeps the freed blocks: 911 MB dirty, of which 730 MB is reclaimable. That is the "dirty heap" lead.
  - **Python** (`app.py:470-505`) runs one measure query per column, and each re-reads the sheet: 1.2 s at 1,024 columns, 3.9 s at 2,048, roughly 4 min at 16,384 by extrapolation.
- **R8. Workbook nodes (N5, N6).**
  - Five confirms of a 100k × 10 workbook took the footprint from 3.7 to 158 MB, about 19 MB per node.
  - After all five were deleted, the footprint was back to 19 MB, but their five cache files (25 MB) stayed on disk. `delete_node` (`sources/routes.rs:194`) does not remove them (N6).
  - The lead's "0.25–0.5 GiB per node" matches sheets of 1,000 to 2,000 columns.
- **Nothing to fix:**
  - **Item 11.** The part of the numeric profile that is not quantiles takes 6 ms. Categorical takes 1.3 + 1.6 ms; date takes 2.8 + 14.4 + 10.1 ms.
  - **L94.** On a 5M-row numeric key, threshold 1000 against 50 costs +0.2, +0.5, +0.7 and +1.0 ms at 50, 200, 500 and 1,000 keys, and nothing at 2,000.

## 3. Options

| Cause | Option (recommended in bold) | Gain | Cost | Exact? | Python |
|--|--|--|--|--|--|
| R1 | **Use the cached source stats on every rowid-route page.** Rejected: estimating fractions from a sample, because it is not exact. | 52-column sorted page 111 → ~10 ms (no NULLs) | ~5 lines | yes | same zeros |
| R1, NULL-heavy | **Defer the fractions, as SPL-22 T4 does (Q5)** | 160 → ~10 ms, then a follow-up | moderate; the frontend already handles it | pending, then exact | Python stays inline |
| R2 | **Late rowid fetch for filtered, unsorted requests** | Deep page 50 → ~10 ms; 52 columns at 1M 264 → ~3 ms | ~40 lines | same rows, insertion order | file order, the same |
| R3 | **One quantile list per numeric column** | Stats 105 → ~75 ms; box chart 55 → ~44 ms | ~6 lines | identical values | same function |
| R4 | **Encode cells straight into a reused buffer, with a 1 MiB writer.** Rejected: DuckDB `COPY`, because its number formats and quoting differ from Python's `csv`. | 2.4 → ~1.2 s (estimate) | ~100 lines | byte-identical | differential test |
| R5 | **Zip level 3 (Q4)**, or level 1 | 5.0 → 3.3–4.1 s; file +12 % (level 1: ~2.8 s, +26 %) | 1 line | same cells | bytes already differ |
| R6, R7 | **Measure in two phases, 16 columns per batch** | Confirm 1.80 → ~1.5 s; 4,096 columns 3.7 → ~2 s, about −350 MB | ~40 lines | same types | same rules |
| R7 memory | **Reject sheets over 4,096 columns with a 422 (Q2)**, or scale `memory_limit` with width | a clear refusal instead of an out-of-memory error after 8 s | small | – | Python takes minutes |
| R8 | **Delete the cache with its last node (N6)**; **attach the cache read-only instead of copying it (N5, Q3)** | Disk; −19 MB per node, −1 GB per 4,096-column node | small; moderate | yes | – |

## 4. Tasks, in order of gain over cost

Each task is one commit with its own red tests. Run the full gate at the baseline, after T5 and at the end. Timing caps are for idle runs on this Mac in the perf profile, and are marked `#[ignore]`. "CI" means a check that runs on every `cargo test`.

1. **T1 (R1): rowid-route pages skip NULL-free source columns.** In `stats.rs:38-41`, build `source` whenever `resolved.rowid_table` is set; `compute_stats` already skips columns whose source fraction is 0.0. Red tests:
   - The fractions match today's on the NULL fixture. A NULL-free column is reported as 0.0 without being measured, which `count_queries` or the captured SQL shows.
   - A row-wise View that redefines a column under its own name (`NULLIF(price, 0) AS price`) still measures that column.
   - Perf: sorted dataset and `/sql` pages at 52 columns without NULLs are at most 30 ms, and at most 2× the 8-column page (today 9.7×).
   - CI: the same ratio, in debug. DuckDB already builds at opt-level 3 there.
2. **T2 (R2): late rowid fetch.**
   - `target.rs:68` also gives filtered requests a `rowid_table`.
   - `builder.rs:180` sends filtered, unsorted, undeduped requests to `SELECT <cols> FROM <cache> WHERE rowid IN (SELECT rowid … LIMIT ? OFFSET ?) ORDER BY rowid`.

   Red tests:
   - Pages at offset 0, offset 500k and the last page match the plain path's rows on the 2M fixture.
   - A live CSV, a column named `rowid` and a View that is not row-wise all keep the plain path.
   - Perf: the reshape deep page is at most 20 ms (the spec cap stays 60), and the 52-column page at offset 1M is at most 30 ms.
   - CI: that page's 52/8 ratio is at most 4× (today 13×).
3. **T3 (R3): one `quantile_cont` list** in `numeric.rs` and `box_plot.rs`. Red tests:
   - p25, median and p75 equal the three separate calls, including on values that `isfinite` excludes and on an all-NULL column.
   - Perf: stats at most 90 ms, box chart at most 50 ms.
4. **T4 (R5): XLSX zip level 3**, by calling `set_zip_compression_level(3)` before `save_to_writer`. Red tests:
   - Perf: XLSX export at most 4.2 s.
   - The existing round-trip tests stay green. Deflate time is not stable enough on CI for a timing check there.
5. **T5 (R6, R7): two-phase measure, 16 columns per batch.**
   - Phase 1 measures `filled`, the numeric ratio and `has_fraction` for every column.
   - Phase 2 measures DATE, TIMESTAMP and `has_time` only for columns below 0.9 numeric and not declared as dates.

   Red tests:
   - Types and values are unchanged on a sheet with numeric, integer, fraction, date-text, timestamp-text, declared-date, 85/15 mixed and text columns, and on a 200-column sheet, which crosses batch boundaries.
   - Perf: confirm at most 1.6 s, and the 4,096-column sheet at most 2.5 s.
   - CI: the 4,096-column sheet confirms.
6. **T6 (R4): CSV encoder rewrite** in `exports/csv.rs`, `shared/encode/export/csv.rs` and `shared/literal.rs`. Red tests:
   - Byte-identical output against Python's `csv` module for every `ExportCell` kind: NULL, quotes, commas, CR/LF, Unicode, ±0, 1e16, 1e-5, NaN, ±inf, large integers, dates, timestamps, lists and structs.
   - Perf: at most 1.6 s.
   - CI: the byte-identity test.
7. **T7 (R8, N6): delete the cache with its last node.** `workbook_key` is shared by nodes over the same workbook and sheets, so the file goes when the last node goes. Red tests: the file is removed; with two nodes on one key it stays until the second is deleted.
8. **T8 (R7, Q2): limit sheet width.** With the default answer, a sheet wider than 4,096 columns gets a 422 that names the limit, before staging. Red tests:
   - 4,097 columns gives a 422 in under 1 s.
   - 4,096 columns gives a 200.
9. **T9 (R1, Q5): defer null fractions on unsorted filtered pages** (L106: T1 already defers sorted undeduped pages). After T2, use SPL-22 T4's pending path when the target has more than 100,000 rows, more than 100 rows match, and nullable columns remain after T1. Red tests: SPL-22 T4's, for undeduped requests. Perf: the 52-column NULL-fixture page is at most 30 ms.
10. **T10 (R8, N5, Q3): workbook nodes attach their cache read-only.** In `mount/workbook.rs:60-73`, through a link in the node's own spill folder, so `lock_down_dirs` still lists no file. A security reviewer rechecks SEC-5 and SEC-6. Red tests:
    - The node's in-memory database holds no tables.
    - The SEC-5 and SEC-6 tests stay green.
    - T7's delete also works while the node is open.
    - Perf records the footprint after five confirms.

**Parked:**
- **One-off source profiles on huge NULL-heavy database tables** (SPL-24 T1 review P3-2): the first sorted request profiles the whole source, even for a selective filter; revisit if large database nodes come into scope.
- **Windows** (L104: needs the VM).
- **Item 11 and L94** (§2): at most 6 ms and 1 ms to gain. SPL-22 T3 also depends on the threshold.
- **The SEC-3 pre-scan** (0.35 s, 19 % of confirm): it guards calamine against crafted input (L44), and folding it into the parse would weaken that guard. Confirm stays at 0.6 of its cap.
- **The dirty heap after a wide import:** macOS reclaims it under memory pressure. Releasing it sooner needs unsafe `malloc_zone_pressure_relief` or an import subprocess.
- **Skip phase 2 for empty columns** (T5 review P3, L111): about 25% off confirming a sparse wide sheet. Small; take it if wide sheets matter.
- **Grouped and uncached SQL Views** (L27, 2.6 s and 0.2 s at 52 columns): the View is evaluated on every request, and T1 cannot reach it because there is no cache. That needs a result-table design.

## 5. Questions

- **Q1.** Every spec §9 case and reshape step passes idle on the reference Mac, and so does e8f76df, the commit the container measured. Should the container misses be closed as machine-bound, with every SPL-24 task judged on this Mac? My default: yes.
- **Q2.** How should wide sheets be handled?
  - (a) Return a 422 above 4,096 columns.
  - (b) Scale `memory_limit` with width: about 1 GiB plus 0.3 MB per column, because 16,384 × 1 needs more than 1 GiB in DuckDB itself.
  - (c) Do (b) up to a cap.

  Python accepts any width but needs minutes once a sheet has a few thousand columns. My default: (a).
- **Q3.** May a workbook node attach its cache read-only, adding that one file to the SEC-5 allowlist (T10)? My default: yes, last, with a security review.
- **Q4.** Which XLSX zip level: 3 (−1.0 to −1.7 s, +12 % size, the level Excel itself uses) or 1 (−2.2 s, +26 %)? My default: 3.
- **Q5.** Should undeduped pages defer null fractions as deduped ones do (T9, with L83's bounds)? My default: yes.
- **Q6.** Should CI run the route, value and width-ratio checks on every `cargo test`, while the timing caps stay `#[ignore]` for idle runs here? My default: yes, behind the switch from SPL-22 Q1.

**Uncommitted:** `[profile.perf]` in `Cargo.toml`, as L104 gives it plus `strip = false`. Nothing else in the repo changed. I deleted `target/perf`, `target/tmp/perf-acceptance` (the harness rebuilds it) and my scratch files.
