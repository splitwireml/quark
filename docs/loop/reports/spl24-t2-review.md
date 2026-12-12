# SPL-24 T2 review: late rowid fetch for filtered, unsorted pages

Worker `spl24-t2-review`, 2026-12-12. Brief `docs/loop/briefs/spl24-t2-review.md`. Scope: the uncommitted diff outside `docs/loop`, plus the untracked tests. Context: plan R2/T2, L104 to L106, and the tests and code reports.

**Verdict: `fix`.** There is one P1. The page route is correct, and its order holds under parallel scans. But the `sql` the page returns, which Find, export and recorded Views rerun, now takes the numbered, sorted shape when it doesn't need to.

## Findings

### P1-1. Filtered, unsorted pages now return a numbered, sorted display SQL. Find, export and saved Views rerun it

`builder.rs:180-226`. The new route sends a filtered, unsorted, undeduped request down the non-plain branch. That branch builds the display from `numbered(display_table, where_shown)`, with `* EXCLUDE (pos)` and `ORDER BY pos ASC`. Before T2, and in Python (`backend/app.py:770`), the display was the plain `SELECT * FROM (SELECT * FROM <t> WHERE …)`. A probe on a 2M-row cached View with `qty > 10` returned this:

```
SELECT * EXCLUDE ("__quark_position") FROM (SELECT * FROM (SELECT row_number() OVER () AS "__quark_position", * FROM "main"."t" WHERE "qty" > 10)) ORDER BY "__quark_position" ASC
```

That string is `result.sql` in the UI:
- Find sends it (`App.svelte:544`).
- Export sends it (`App.svelte:581`).
- `stopRecording` stores it as the version's SQL (`App.svelte:1957`).
- `runSqlAndAddView` stores it as a new View's SQL (`App.svelte:2429`).

All of them now pay for a `row_number()` window and a full sort of every filtered row.

**Failure scenario.** A user filters a 2M-row dataset, records the change, then filters the recorded View again. The probe measured that View's pages in debug, median of 5:

| SQL of the saved View | Page 1 | Page 5,001 |
|--|--:|--:|
| Pre-T2 plain shape | 2.6 ms | 4.4 ms |
| T2 shape | 46.5 ms | 69.3 ms |

That is 16 to 18× slower, on every page of that View, for good. Every export and every Find over a filtered page also sorts the whole filtered set. The user also sees the noisier SQL in the SQL panel, and it no longer matches Python.

**Why it isn't needed.** The numbered display exists for sort tie-breaks (L23, L27). With no sort and no dedupe, the plain display already returns rows in insertion order, which is the page's new order. The probe confirmed that page, result table, display and Find numbering all agree.

**Fix.** In `build_with_rowid`, when the request has no sorts and no dedupe, keep `display` as `SELECT * FROM (SELECT * FROM {display_table}{where_shown})`. Only `ordered`, `page` and `kept` should take the rowid route. Add a test: a filtered, unsorted page on the dataset and on `/sql` returns that plain `sql`, with no `row_number`, and its rows match the page's rows.

### P3-1. The order guard can't tell the outer page `ORDER BY` from DuckDB's own order preservation

Mutation: drop `ORDER BY {order}` from the page query when `page_order` is empty. `late_fetched_pages_return_the_plain_paths_rows_in_its_order` stays green. DuckDB 1.5.4 keeps insertion order through the `rowid IN` semi-join anyway, so the result is still correct. Keep the explicit `ORDER BY`: it sorts 100 rows and costs nothing. No change needed. This is noted only so that nobody reads the guard as covering it.

### P3-2. The first filtered page on a large cache now runs a full source profile

T1's `source_stats` profiles every projected column of the cache once per cache table. Before T2, a filtered page only measured its matching rows. L106 accepts this, and it runs once (the stats cache keeps it), so this is noted, not a defect. The no-NULL width fixtures don't show it.

## Checks

1. **Order and rows. OK.** The inner `SELECT rowid … WHERE … LIMIT ? OFFSET ?` relies on `preserve_insertion_order`. Nothing in `src` turns it off, and `exports/stream.rs:72` already relies on it.
   - Adversarial probe: a 3M-row cache (about 25 row groups), `SET threads = 8`, and a 1 % filter (`qty = 7`).
   - Pages 1, 2, 37, 50, 99, 100 and the last, three runs each, on the dataset and on `/sql`.
   - Every page equalled `… WHERE qty = 7 ORDER BY rowid LIMIT 100 OFFSET n`.
2. **Consistency across features. Order OK, cost not (P1-1).** Probe at offset 500k on the dataset and on `/sql`:
   - Six repeats of one request: the result table was built, then served from. Every response had the same rows.
   - The display SQL with `LIMIT 100 OFFSET 500000` returned the page's rows.
   - Find's `row_number() OVER () - 1 … FROM query(?)` numbering over the display SQL put the same rows at 500,000 to 500,099.
   - Export streams the same display SQL, so it agrees as well. Page-during-export locking is unchanged.
3. **Routes. OK.**
   - Live CSV, a real `rowid` column, no-op-`LIMIT` and `GROUP BY` Views stay plain (test).
   - `"TABLE" if !dedupe && sorted` is the old condition, unchanged once `filtered` is added. The new unit test covers an uncached TABLE.
   - `relation/filtered.rs` passes `false`, so analysis relations are unchanged.
   - `run_null_fractions` passes the same flag as the page, so its stats key matches.
   - Dedupe and sorts still get `ORDER BY {order}` inside, because `page_order` drops it only when there is no qualify and the order is the position alone.
   - Cell-edited Views (SPL-22 T2): probed a `cast_to_type` edit on row 1,234 of a 300k-row View, filtered on the edited column (`qty > 700`, one row), at `qty > 98` page 1 and at `qty > 50` page 300. All matched a direct `LIMIT/OFFSET` over the edited SQL.
4. **The two updated tests. OK.**
   - `deferred_fractions`: the old inline expectation becomes pending, then the exact 0.25 from the follow-up. The test also checks equality with a 100k-row inline target and reuse by the next page. That covers the L106 deferral and keeps the value check.
   - `sort_stats`: still asserts the exact count and that it doesn't change across both sorted requests, plus rows, totals and fractions. The filtered count rises 1 → 2 for the one source profile.
5. **Tests aren't vacuous. OK.**
   - Mutating `plain` back to `orders.is_empty()` turns `fetch_late` and `late_fetched_pages…` red: the lead parameters no longer bind. `undeduped_filtered_page_defers…` goes red too.
   - Dropping the outer order: see P3-1.

The probe file and scratch backups were removed. Source files were restored exactly and checked with `git diff --stat`.

## Gate

```sh
docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path
cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance filtered_deep_page_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
```

- Quick gate: **PASSED**.
- Four binaries: **18 passed** (10 deferred, 3 source, 2 sort, 3 late).
- Width ratio: **ok**. Dataset 4.35 → 6.75 ms; `/sql` 4.75 → 7.23 ms, both within 4×.
