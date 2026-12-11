# SPL-21 sort ties, step 1: failing tests (spl21-tests)

Note: a full gate ran in another worktree throughout, so timings here are noisy.

## Tests

All in `crates/quark-core/tests/sort_ties.rs` (new integration test file, 248 lines), on public APIs
(`Engine::new`, `run_page`, `find_cell`, `prepare_sheet` + `write_export`, `build_query`). Fixture:
an in-memory table `t(id, price, tag)` with `price = hash(i) % prices` and `tag = 'r' || id || 'x'`
(a substring only its own row contains, for Find). Default DuckDB thread count (10 cores here).
The View is `Target::Sql("SELECT * FROM t")` sorted by `price DESC`, as the UI sends `/sql`.

| Test | Line | What it checks |
|---|---|---|
| `sorted_view_with_ties_returns_the_same_page_on_every_run` | sort_ties.rs:99 | Issue repro: 2M rows, 1,000 prices, page at offset 500,000 via `run_page`, 5 fresh engines (as after restarts, so no result table or cache answers). All 5 pages identical. |
| `sorted_query_with_ties_pages_through_every_row_once` | sort_ties.rs:115 | 300k rows, 100 prices. `build_query(...).ordered` paged as `fetch_page` does (`LIMIT ? OFFSET ?`), 30 pages of 10,000, each its own query. Concatenated ids: 0 repeats, 0 gaps. |
| `sorted_view_with_ties_pages_through_every_row_once` | sort_ties.rs:143 | Same through `run_page`, 300 pages of 1,000 on one engine: early pages run the ordered query, later ones the result table the 2nd request starts. 0 repeats, 0 gaps. |
| `page_find_and_export_agree_on_a_sorted_view_with_ties` | sort_ties.rs:207 | 1M rows, 1,000 prices, page 501 of 100 via `run_page`. Find (`find_cell` on the page's reported `sql`, as App.svelte sends `result.sql`) must select page rows 0, 37, 99 at offset+index; CSV export of the same `sql` must hold the page's ids at the page's place, in order. |
| `display_sql_of_a_sorted_view_is_a_stable_order` | sort_ties.rs:236 | The display SQL the page reports (what Find and export rerun), 2M rows / 1,000 prices, offset 500,000, 5 runs on one engine: one order. |

## Failure output and rate

Failed **5 of 5 tests in 10 of 10 runs** (`cargo test -p quark-core --test sort_ties`, ~2.6 s per run,
also while the other gate loaded the machine). Sample output:

```
sorted_view_with_ties_returns_the_same_page_on_every_run: 5 different pages at offset 500,000 in 5 runs
display_sql_of_a_sorted_view_is_a_stable_order:          5 orders in 5 runs
sorted_query_with_ties_pages_through_every_row_once:     pages repeated 7883 rows and skipped 7883
sorted_view_with_ties_pages_through_every_row_once:      pages repeated 1685 rows and skipped 1685
page_find_and_export_agree_on_a_sorted_view_with_ties:   Find's (row, id) against the page's
  left:  [(49580, 80212), (50028, 696495), (50313, 978924)]
  right: [(50000, 80212), (50037, 696495), (50099, 978924)]
```

Passability check: with a throwaway patch appending `"id" ASC` to plain sorts in
`build_with_rowid` (reverted at once, builder.rs unchanged), all 5 pass. So Find's
`row_number() OVER ()` over the display SQL and the CSV export keep the ORDER BY order once ties are broken.

No gating needed: no fixture needs `#[ignore]`; the file runs in ~2.6 s in the normal suite.

## Width check

`crates/quark-core/tests/perf_acceptance/sorted.rs:51`
`sorted_view_with_ties_costs_the_same_at_8_and_52_columns`, `#[ignore]`d like the other perf cases.
Reuses the SPL-13 2M-row 8- and 52-column (30 VARCHAR) sources from `perf_acceptance/dedupe.rs`
(made `wide`, `median_of`, `add_widths`, `timed_sql_page` `pub(super)`; registered in `main.rs`).
Sorts by `grp` (50 values, ~40,000 ties each) with a fresh filter per request so the sorted query
itself runs, not a result table. Times the first page and the page at offset 1,000,000 on the dataset
route and on `/sql` with the View's SQL; median of 5 after a warm-up; 52 columns must be within 1.5x
of 8, under a loose 2,000 ms cap.

Run: `cargo test -p quark-core --release --test perf_acceptance -- --ignored --nocapture sorted_view_with_ties`

**FAILS today** (release, 17 s, other gate running). The plain sorted page, with no tie-break yet, already grows with width:

```
step                                                           8 cols   52 cols   ratio
dataset, sorted by grp: page at offset 0                       15.8 ms  199.3 ms  12.6x
/sql,    sorted by grp: page at offset 0                       17.9 ms  166.1 ms   9.3x
dataset, sorted by grp: page at offset 1,000,000               64.7 ms  477.4 ms   7.4x
/sql,    sorted by grp: page at offset 1,000,000               64.3 ms  512.6 ms   8.0x
targets missed: all four "within 1.5x" rows; every absolute time is under the 2,000 ms cap
```

**Needs a ruling.** The brief expected this case might pass today. It fails because a plain sort
carries every column through the sort, unlike the dedupe rowid route (`dedupe::cached`: sort the
narrow rowids, LIMIT, then fetch the payload). Choose one:
(a) keep the 1.5x bar, so the fix also moves plain sorts onto a narrow-key, late-fetch page query
(bigger scope, meets the CTO rule fully), or
(b) measure the *tie-break's own* cost: tie-broken time over today's untie-broken time, held to the
same ratio at 8 and 52 columns. The case would need rewording for (b).

## Gate list

```
docs/loop/gate.sh quick sorted_view_with_ties_returns_the_same_page_on_every_run sorted_query_with_ties_pages_through_every_row_once sorted_view_with_ties_pages_through_every_row_once page_find_and_export_agree_on_a_sorted_view_with_ties display_sql_of_a_sorted_view_is_a_stable_order
```

Each name is unique in the workspace (the ignored perf case does not match any of them). Plus the
width case by hand in release with the command above.

## For the code worker (not changed here)

- `crates/quark-core/src/features/pages/service/tests.rs:317` asserts the exact display SQL
  `... ORDER BY "x" DESC`. A tie-break in the display SQL changes that string.
- **Shared pytest:** `tests/test_backend.py:822` asserts the `/sql` display SQL `endswith('ORDER BY "total" DESC')`,
  for both backends. A tie-break term after the sort breaks it under `QUARK_TEST_BACKEND=rust`.
  Needs a ruling (keep the display SQL ending as is, e.g. tie-break inside, or relax the shared
  assertion for both backends).
