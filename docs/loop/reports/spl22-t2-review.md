# SPL-22 T2 review

Worker: `spl22-t2-review` (opus-max, L89), 2026-12-12. Scope: the uncommitted diff, minus `docs/loop`. Read against `docs/perf/spl22-plan.md` (Case 1, option 1A, and T2), L83, L85, L88 and the T2 tests and code reports. The production files match the code report's SHA-256 values.

**Verdict: ship.** No P0 or P1. The rewrite to `rowid + 1` gave exactly the original SQL's rows and values on every input I could construct that the classifier accepts. Every shape the brief lists stays generic. Four P2s follow. P2-1 is cheap and guards the one new assumption T2 adds, so I'd take it. The rest are optional.

## Gate (run by this reviewer)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick` with the code report's 7 filters | **GATE PASSED**: fmt, clippy, 11 architecture tests, all 7 filters ok |
| `QUARK_PERF_WIDTH=ratio`, all six `the_same_at_8_and_52_columns` cases (debug) | pass. The tightest page ratio is 1.24× against 1.5× (SPL-13 formula, dedupe on `p2`). Cell-edit pages run 1.14–1.18× and cell-edit counts 1.04–1.07×. The sorted relative-width gate uses at most 0.71 of its bound. |
| 2M parity: `cell_edited_views_keep_the_same_rows_on_the_fast_and_the_numbering_path`, `an_edited_row_that_wins_its_group_is_kept_at_2m_rows` | pass. Both are in the same run as the width cases: 8 passed in 128 s. |
| `tests/test_backend.py -k "dedupe or deduped"` | 13 passed on Python, 13 passed on Rust (dev server rebuilt from this tree first) |
| `tests/test_ci_supply_chain.py` | 56 passed |

## Correctness checks

**1. The equivalence.** It holds as long as three facts hold. I checked each one.
- **The slow path numbers rows in rowid order.** `PhysicalStreamingWindow` is `FIXED_ORDER` and keeps the default `ParallelOperator() = false`. `Pipeline::ScheduleParallel` then runs the whole scan pipeline on one thread (DuckDB 1.5.4 source, `physical_operator.hpp:106` and `pipeline.cpp:111-115`).
- **The engine keeps insertion order.** `duckdb_config()` doesn't change `preserve_insertion_order`, so the cache import's CTAS writes rows in file order.
- **Rowids are dense from 0.** This is the new assumption: SPL-13 only needed rowids in order, but T2 compares `rowid + 1` with a literal row number. Both real 2M caches from this run's import (parquet, then CTAS into a file) were opened read-only. Each has 2,000,000 rows, max rowid 1,999,999, `rowid = id` on every row across 17 row groups, and `row_number() OVER () = rowid + 1` everywhere at 10 threads.

**2. Live, partial and rebuilt caches.** Only a View built as `SELECT * FROM "cache_…".main.data` gets the `quark:columnar` comment, in all three places that create one (`engine.rs`, `mount.rs`, `joins.rs`). So a live-file View never reaches `cached()`. The import writes `*.partial` and renames it only after the CTAS and close. Only `final_path` is ever attached, read-only. A rebuild from the same file key repeats the same CTAS, so it gets the same order. TABLE datasets (database files, sheets) never take this route, because `cached()` requires `VIEW`. That matters: `sort_positions.rs` shows TABLE datasets can have rowid gaps.

**3. Adversarial probe.** A scratch test, compiled outside the repo against this tree's `quark_core` rlib, ran on a 600,000-row cache (5 row groups, 10 threads). Each SQL was compared with the same SQL over a no-op `LIMIT` (the numbering path) on 6 requests: dedupe on grp, sku (pages 1 and 4,321) and price; dedupe with no sort; and a filtered dedupe. Each comparison covered the full body (rows, totals and every column's stats) except `sql` and `elapsed_ms`.
- **Takes the rowid route and matches on every request:**
  - edits of rows 450,000, 500,001 and 599,999 (later row groups), and two stacked edits with the second far out;
  - an edit over a `*` level over an edit;
  - the numbering exposed as a column, where `n = id + 1` on every row checked;
  - the numbering inside a CASE, a named empty window (`WINDOW w AS ()`), two numberings in one level, and a numbering over a numbering;
  - the numbering at the top level with an explicit column list;
  - a `nullif` formula, then an edit;
  - user filters and dedupe on the exposed number itself.
- **Stays generic**, which is correct:
  - a cross join, UNION ALL, QUALIFY, `USING SAMPLE` or `TABLESAMPLE` below the numbering;
  - a WHERE two `*` levels down, or DISTINCT ON;
  - ORDER BY or LIMIT at the numbering level;
  - `OVER w` with `WINDOW w AS (ORDER BY …)`, or a `ROWS` frame;
  - an intermediate alias `RowID`, or a cache with a real `RowId` column;
  - a live View with no cache comment;
  - `unnest` or `unlist` below the numbering (`duckdb_functions()` lists `unnest` only as `table`);
  - a `* EXCLUDE`, `COLUMNS(*)` or `s.*` level, a scalar subquery, a CTE, or `random()` below the numbering;
  - a numbering directly over the dataset, with no subquery.
  
  `row_number() FILTER (…)` is a parser error, and `lag(row_number() OVER ())` a binder error, on both routes.

**4. `*` propagation.** A level holding a plain `*` adds no second `rowid`. In every case I tried, the explicit list above picked its columns by name. Two shapes put `rowid` in a level's output twice:
- `SELECT *, *, row_number() OVER () …` takes the rowid route and matches. Both copies are the same cache rowid.
- The pattern stars in P2-2 below.

A plain `*` never drops or reorders a column. Where the carried `rowid` lands mid-row at the top, `roundtrip::preserves` (rowid last, names and types exact) sends the View generic.

**5. Python parity.** I read `test_deduped_mutation_views_keep_each_groups_first_row_over_every_row`. Its edited case raises row 12 (`pos` 11, group 5) to price 50 under dedupe on grp, sorted by price descending. The expected page comes from DuckDB over the same CSV, with `CASE WHEN pos = 11 THEN 50 …`, so it is an oracle independent of both backends. It passes on both. That test proves the results but not the route on Rust; `cell_edit_routes.rs` and the 2M cases assert the route.

**6. The tests are not vacuous.**
- The unit route tests assert the route is taken on the fast SQL and *not* taken on the numbered SQL.
- `an_edited_row_that_wins_its_group…` checks an independent fact: `id` 1233. A `rowid` instead of `rowid + 1` mutant fails it.
- A cell-edit width case that fell back to generic fails its page ratio, which was 6.9× before T2.
- In ratio mode `Table::finish` still asserts every kept target.
- Fresh `above()` and `by_group()` values keep the stats and result caches from answering repeated runs.
- Interleaving with one warm-up per width puts a slow spell on both sides of each ratio.
- `sorted.rs` joining the CI step was in the tests brief.

## Findings

**P2-1: nothing in the suite edits a row past the first row group, so the new density assumption isn't pinned.** Every edit test uses row 1,234 (on 3,000 rows and on 2M) or pytest row 12. All of them fall in row group 0. The 2M parity case compares pages ordered by position, and those survive rowid gaps.
*Failure scenario:* a later import change leaves gaps after row group 0. Two examples: `columnar.rs` deletes rows it can't parse, or the CTAS is split into insert-and-delete batches. Then `edit(row 150,001)` on the rowid route silently changes the row with rowid 150,000, which is now another source row, and every test stays green.
*Fix:* edit a late row and assert its identity. Either:
- in `an_edited_row_that_wins_its_group_is_kept_at_2m_rows`, also edit row 1,999,000 and expect `id` 1,998,999; or, better,
- in the shared pytest, edit row 150,001 instead of 12. That row is `pos` 150,000, group 5, and its price is raised to 50, so it still wins group 5. It is past the first 122,880 rows, and it pins Python's file numbering too.

**P2-2: the new STAR arm accepts a plain `*` at any depth, not only as a select-list item.** DuckDB parses the pattern stars `* LIKE '%'`, `* ILIKE …` and `* SIMILAR TO …` as a function (`~~`, `~~*`, `regexp_full_match`) wrapping a plain STAR. Every other nested star is a binder error, and `f(*)` parses with no STAR child.
*Concrete input:* `SELECT "id","grp","price","n" FROM (SELECT * LIKE '%', row_number() OVER () AS "n" FROM (SELECT * FROM main.t) AS s) AS x` takes the rowid route. Its middle level outputs `rowid` twice: once from the pattern expansion, which picks up the carried column, and once pushed by `carry_position`.
*Today it is correct:* both copies are the same cache rowid, so the probe matches. At the top level the visible check sends it generic.
*Why fix it:* correctness then rests on duplicate names happening to bind to identical values, and a DuckDB change to pattern-star expansion would break that silently.
*Fix:* accept STAR only as a direct `select_list` element, checked in `source()` or with a root flag in `row_wise`. Pattern stars then stay generic, which is the behaviour before T2.

**P2-3: behaviour change to note in the Handoff.** T2 also puts sort-only requests (no dedupe) on edited Views onto the rowid route. Ties then break by source position, not by the L27 all-columns key.
*Concrete input:* a cache with `id = 3000 - i` and `qty = i % 10`, an edit of row 5, sorted by `qty` ascending. The first page's ids are 3000, 2990, 2980… with T2, and 10, 20, 30… before it.
No rows are at risk:
- Both orders are deterministic.
- In each case the page and its display SQL agree.
- An edit made earlier under a sort keeps the ORDER BY it baked in.
- Datasets and formula Views already break ties this way (L24, L27).

A saved View that is sorted and edited will reopen with its tied rows in a new order. Suggest adding a line to the SPL-22 Handoff for SPL-28 QA. No code change.

**P2-4: the CI step can't fail if its filter matches nothing.** `test_width_ratios_run_only_on_macos_core` pins the `run:` string, but nothing checks that `the_same_at_8_and_52_columns` still names the six cases.
*Failure scenario:* a rename leaves the macOS step running 0 tests, and it stays green.
*Fix (optional):* in that pytest, assert that `crates/quark-core/tests/perf_acceptance/*.rs` defines at least 6 `fn …the_same_at_8_and_52_columns`.

## Notes (no action for T2)

- **Perf gap, not a correctness issue:** a top-level `*` over a numbering level stays generic, because `rowid` lands mid-row. An example is `SELECT *, row_number() OVER () AS n FROM (SELECT * FROM data)`. So does numbering directly over the dataset with no subquery. The UI produces neither: edits and formulas use explicit column lists.
- **Edge case shared by both routes:** on the rowid route a projection is evaluated only for the rows it needs. A bad `cast_to_type` value on a column that is never selected could surface on one route and not the other. The UI's commit request runs generic stats over every row first, so such an edit never saves. This is the same class SPL-13 and T1 already carry.
- **Pre-existing lead, outside T2:** an edit over a `DISTINCT ON` View numbers a non-deterministic row set on the generic path. Across 4 runs, 5 of 6 requests returned different pages. `hasVolatileRowOrder` doesn't catch it. It's L27 territory; log it if wanted.
- **CI headroom:** these figures are local and in debug. The first macOS CI run is the real check.

Scratch probes, the logs and the regenerated 1.1 GiB fixture under `target/tmp/dedupe-acceptance` were deleted after recording these results. No repo file was changed apart from this report.
