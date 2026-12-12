# SPL-22 T4 tests (red): deferred null fractions

Worker `spl22-t4-tests`. Brief: `docs/loop/briefs/spl22-t4-tests.md`. Plan: `docs/perf/spl22-plan.md` (case 3, option 3b, T4). Ledger: L83(b), L85 Q3, L94.

**Status:** measured, T4 needed, red tests written. No production logic changed. Nothing committed.

## Step 1: measurement (HEAD `1fd2d12`)

The first `/sql` page on the NULL fixture (2M rows, ~5% NULLs per column except `id` and `sku`). Debug test build, which is how CI runs it; DuckDB runs at opt-level 3. Fresh `id >` filter, `price DESC`, 100 rows. Interleaved, one warm-up, median of 7. Two runs:

| Dedupe key (rows kept) | 8 col, ms | 52 col, ms | Ratio | ≤1.5× | ≤300 ms |
|--|--|--|--|--|--|
| `sku` (unique, ~2M) | 132.0 / 112.0 | 268.5 / 258.0 | **2.03× / 2.30×** | **no** | yes |
| `grp` (51) | 76.9 / 75.6 | 102.7 / 101.0 | 1.34× / 1.34× | yes | yes |
| `qty` (101: 100 values + NULL) | 74.8 / 78.0 | 115.0 / 115.1 | **1.54×** / 1.48× | borderline | yes |

`sku` misses 1.5× on both runs, so step 2 went ahead. A page that keeps just over 100 rows (`qty`) sits right on 1.5×. The temporary probe that made these numbers has been removed (`nulls.rs` restored from git before the new test was added).

## Step 2: red tests

### Backend: page and follow-up (`crates/quark-core/tests/deferred_fractions.rs`, new)

Fixture: an in-memory engine with an attached `cache_<hash>` table, the `sort_stats.rs` pattern. `id`, `k = i % 1000` and `k100 = i % 100` have no NULLs. `n` is NULL for a quarter of the `k` groups and `n100` for a quarter of the `k100` groups. Both are functions of the key (mod 4 divides 100 and 1000), so the fraction over kept rows is exactly 0.25 whichever row of a group is kept. Each test runs on both the dataset target and the `/sql` target.

| Test | Plan item | Now |
|--|--|--|
| `deduped_page_over_100_kept_rows_defers_nullable_fractions` | >100 kept over cached NULLs: `null` for nullable, 0.0 for NULL-free, exact total (150,000 rows, dedupe `k`, 1000 kept) | FAILED: `n` is 0.25, not null |
| `follow_up_fills_the_deferred_fractions_exactly` | follow-up gives the exact fractions, same columns as the page | does not compile (`run_null_fractions` missing) |
| `follow_up_matches_the_inline_fractions_of_a_small_target` | follow-up = inline result (inline measured on a 100,000-row target) | does not compile |
| `next_page_reads_the_follow_up_from_the_stats_cache` | page 2 after the follow-up runs no count query and carries its fractions | does not compile |
| `deduped_page_of_at_most_100_kept_rows_stays_inline` | ≤100 kept stays inline | passes (guard) |
| `deduped_page_of_a_target_of_at_most_100_000_rows_stays_inline` | ≤100,000 target rows stays inline (L85 Q3) | passes (guard) |
| `undeduped_filtered_page_stays_inline` | undeduped pages are not deferred (L85 Q3, SPL-24 lead) | passes (guard) |

I checked the run_page-only results with a temporary `todo!()` stub in place of the follow-up. The stub was removed afterwards.

### Backend: routes (`src/features/pages/routes/tests/null_fractions.rs`, new; `mod null_fractions;` in `routes/tests.rs`)

| Test | Now |
|--|--|
| `follow_up_routes_return_the_page_columns_and_total` (dataset and `/sql`, 200, JSON, `columns` = the page's, `total_rows`) | FAILED: 404 |
| `follow_up_routes_reject_a_bad_request_as_the_page_route_does`: page 0, page_size 0 / 1001, unknown dedupe column, non-SELECT SQL, two statements, missing `sql`. The status is 422 and the body is byte-equal to the page route's | FAILED: 404 |
| `follow_up_routes_report_an_unknown_node_or_dataset` (404 with the page route's details) | FAILED: `"Not Found"` |

I confirmed that the page route itself returns 422 for every bad case.

### Perf (`tests/perf_acceptance/nulls.rs`)

`deduped_view_with_nulls_costs_the_same_at_8_and_52_columns`: the first page deduped on `sku` and on `grp`, each at most 1.5× and 300 ms (`QUARK_PERF_WIDTH=all`). The follow-up (`POST /sql/null-fractions`, deduped on `sku`) is timed at both widths and recorded with no cap. Now it fails with a 404 on the follow-up; before the routes existed, the `sku` ratio was also missed (see above). Test-only support: `Sources::app` is now `pub(super)` in `dedupe.rs`.

Guard: `tests/test_ci_supply_chain.py` now requires at least 8 width cases (was 7), for the same reason T3 raised it: with 8 cases, renaming one file's case must still trip the guard. Passes (3 of 3).

### Frontend (`frontend/tests/null-fractions.test.js`, new; added to `npm test`)

Imports a new pure module `src/lib/null-fractions.ts`, which doesn't exist yet (ERR_MODULE_NOT_FOUND → 1 failing file; the other 167 tests pass):

- `isNullFractionPending(column)`: true only for `null`.
- `nullFractionsKey(request)`: the follow-up's identity. It ignores `page` and `page_size`, and changes with `sql`, filters and dedupe.
- `mergeNullFractions(result, followUp, askedKey, currentKey)` merges by column name and fills only pending columns. It keeps rows, total and sql. When the keys differ, it returns the **same object** unchanged (stale follow-up dropped).
- `columnsAtNullFraction(columns, fraction)` is hide-by-null without pending columns. Note `null >= 0` is `true` in JS, so App.svelte:2613's inline filter would hide pending columns at 0 today.

## Contract the tests fix (for the code worker)

1. `PageMeta.columns[].null_fraction` serialises as JSON `null` when pending (`ColumnSummary.null_fraction: Option<f64>` or equivalent). `total_rows` is always exact.
2. Defer only when **all** of these hold: deduped, the cached rowid route, kept rows > 100, and target rows > 100,000. NULL-free source columns stay 0.0 (from source stats).
3. `pub fn quark_core::features::pages::service::run_null_fractions(engine: &Engine, conn: &Connection, target: &Target, request: &QueryRequest) -> ApiResult<impl Serialize>` serialises to `{"columns": [ColumnSummary…], "total_rows": u64}`. It writes the full entry to the stats cache under the page's key, so the next page uses it with no count query.
4. Routes: `POST /api/nodes/{node_id}/datasets/{dataset}/null-fractions` and `POST /api/nodes/{node_id}/sql/null-fractions`. Same body, validation, errors (422 / 404) and reader ordering as the page routes. JSON only.
5. Frontend: create `src/lib/null-fractions.ts` with the four exports above. Then wire them in. In `api.ts`, add the two fetchers (`api.ts` imports without extensions, so node can't load it and it isn't unit-tested). In `App.svelte`, fire the follow-up when any column is pending, merge it, and use `columnsAtNullFraction` in `hideColumnsAtNullFraction`. In `types.ts`, `null_fraction: number | null`. Pending states belong in NullGauge, ColumnHeaderCell (`nullPercent`) and ColumnsMenuPopover:311. Those Svelte components have no unit harness, so the pending UI is for review, not a gate test.
6. Python is unchanged and always inline. The pytest `test_filtered_deduped_query_metadata_and_stats_share_rows` must stay green.

## Gate state

| Check | Result |
|--|--|
| `cargo fmt --all --check` | pass |
| `cargo clippy -p quark-core --profile test --lib --test perf_acceptance -D warnings` | pass |
| clippy / build of `deferred_fractions` | fails, by design: unresolved `run_null_fractions` |
| `cargo test -p quark-core --test architecture` | 11 of 11 |
| `uv run pytest -q tests/test_ci_supply_chain.py -k width` | 3 passed |
| `npm test` (frontend) | 167 pass, 1 red file (new) |

`gate.sh quick` was not run, because it fails by design while `deferred_fractions` doesn't compile.

## Gate list for the code worker

```
cargo test -p quark-core --locked --test deferred_fractions
cargo test -p quark-core --locked --lib -- null_fractions
QUARK_PERF_WIDTH=all cargo test -p quark-core --locked --test perf_acceptance deduped_view_with_nulls_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest -q tests/test_ci_supply_chain.py -k width
uv run pytest -q -k test_filtered_deduped_query_metadata_and_stats_share_rows
npm --prefix frontend test
```

Gate filters: `deferred_fractions`, `null_fractions`, `deduped_view_with_nulls_costs_the_same_at_8_and_52_columns`. The width case skips without `QUARK_PERF_WIDTH`, so the quick gate alone proves nothing about the ratio.
