# SPL-24 T2 red tests: late rowid fetch for filtered, unsorted pages

spl24-t2-tests, 2026-12-12. Plan `docs/perf/spl24-plan.md` R2/T2; L104, L105, L106. No production code changed.

## Tests

| Test | File | Today | Why |
|--|--|--|--|
| `late_fetched_pages_return_the_plain_paths_rows_in_its_order` | `crates/quark-core/tests/late_rowid_fetch.rs` (new) | green (guard) | 2M-row cached View in memory. `qty > 10` (plus an `id > floor` filter that keeps every row, so each page has its own result key and none is served from a result table). Pages 1, 5,001 (offset 500k) and the last page, on the dataset, on `/sql` `SELECT * FROM main.t` and on a row-wise formula View (`price * 2 AS p2`). Each page must equal, row for row and in order, a direct `SELECT * FROM (<view>) WHERE qty > 10 LIMIT 100 OFFSET n`, compared as `to_json` objects. `total_rows` must match too. |
| `filtered_unsorted_pages_on_cached_and_row_wise_targets_fetch_late` | same | **red** | All three targets above. Fails because each page query is `SELECT * FROM (SELECT * FROM (… WHERE ("qty" > ? AND "id" > ?))) AS result LIMIT ? OFFSET ?`, with no `rowid IN (`. All three were listed as plain, so all three are red. |
| `live_files_rowid_columns_and_non_row_wise_views_keep_the_plain_path` | same | green (guard) | A dataset View over a live CSV with no cache comment. A no-op-`LIMIT` View and a `GROUP BY` View on `/sql`. A cache whose table has a real `rowid` column, on the dataset and on `/sql`. None of them may use `rowid IN (`. |
| `filtered::filtered_deep_page_costs_the_same_at_8_and_52_columns` | `tests/perf_acceptance/filtered.rs` (new) | **red** (debug, `QUARK_PERF_WIDTH=ratio`) | Page 10,001 (offset 1M), unsorted, with a fresh `id > -1-k` filter, on the width fixtures, with interleaved medians. 52/8 must be at most 4×. Measured: dataset 30.1 → 387.7 ms (12.9×), `/sql` 30.0 → 399.3 ms (13.3×). This is CI's width case. |
| `filtered::filtered_pages_at_52_columns_meet_the_30_ms_cap` | same, `#[ignore]` | **red** | The 30 ms cap at each width, plus the 4× ratio. In debug, 52 columns took 401.8 / 398.1 ms, against 29.9 ms at 8 columns, so it misses for the timing reason. |
| `filtered::reshape_deep_page_meets_the_20_ms_target` | same, `#[ignore]` | **red** | The reshape deep page (`qty > 10` at offset 1M on the shared 2M-row CSV's cache, `perf()`), the median of 5 with fresh filters, against 20 ms. In debug it took 53.7 ms. The 60 ms spec step in `two_million_row_csv_meets_the_targets` is unchanged. |

**Route probe.** The fixture's connection runs `CALL enable_logging('QueryLog')`. `page_query` truncates the log (`CALL truncate_duckdb_logs()`), runs one page, and asserts that exactly one logged query contains `LIMIT ? OFFSET ?`. That query is the page query. The route is late when it contains `rowid IN (`. So the code worker should keep `LIMIT ? OFFSET ?` bound as parameters, in a single page query. The plan's shape, `WHERE rowid IN (SELECT rowid … LIMIT ? OFFSET ?) ORDER BY rowid` (through `BuiltQuery.page`), does both.

I didn't run the perf cases in the perf profile (disk rule: 16 GiB free). DuckDB is already opt-level 3 in debug, and the plan gives the perf-profile figures: 50.0 ms deep page, 19.8 → 264.2 ms at offset 1M.

## Harness changes (test code)

- `perf_acceptance/main.rs`: adds `mod filtered;` and its doc line. `is_ratio` also keeps steps ending in `within 4x` in ratio mode.
- `perf_acceptance/sorted.rs`: `timed_dataset_page` is now `pub(super)`, so that `filtered.rs` can reuse it.
- `tests/test_ci_supply_chain.py`: the width-case guard now expects at least **10** cases (it was 9). With 10, renaming `cell_edits.rs` leaves 9, so the rename test still fails as it should. All 3 width guard tests pass.

## Notes for the code worker

- With `rowid_table` set on filtered requests, `stats.rs` builds `source` for them too (T1's code). The no-NULL width fixtures then measure no column, which the 4× ratio depends on.
- Plan T2 scopes the change to filtered requests. An unfiltered, unsorted page stays on `ServeDirect`/plain, and no test covers it.

## Gate list

```
docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest -q tests/test_ci_supply_chain.py -k width
```

Whole binary: `cargo test -p quark-core --locked --test late_rowid_fetch`. The second command runs every width case, so T1's and SPL-22's stay green too. To run only T2's: `… --test perf_acceptance filtered_deep_page_costs_the_same_at_8_and_52_columns …`.

Perf, idle on this Mac (L104/L105). Build with `--profile perf`, run from `crates/quark-core`, and delete `target/perf` afterwards:

```
cargo test --profile perf -p quark-core --test perf_acceptance --no-run
../../target/perf/deps/perf_acceptance-* --ignored --nocapture --test-threads=1 filtered_pages_at_52_columns_meet_the_30_ms_cap reshape_deep_page_meets_the_20_ms_target
../../target/perf/deps/perf_acceptance-* --ignored --nocapture --test-threads=1 two_million_row_csv_meets_the_targets
```

The last command checks that the 60 ms spec step and the rest of the reshape table stay green.

`gate.sh quick` passes build, fmt, clippy (`--workspace --all-targets -D warnings`) and architecture. It fails only on `filtered_unsorted_pages_on_cached_and_row_wise_targets_fetch_late`, as intended.
