# SPL-21 fix round 1

Working tree: `rust-desktop/macos-backlog`, over HEAD
`beef9f25bbedd72a74c3681e137c741ee030f9e6`. Existing worker changes were preserved.

## Findings

- **SPL21-R1 (P1): FIXED.** Plain sorts without a proven physical-rowid projection now
  append every visible output column in ascending order after the user's sorts, in both
  the execution query and display SQL. They no longer number an unordered SQL result.
  This includes GROUP BY and one-to-many joins; identical full output rows are interchangeable.
  Dataset and proven cached row-wise SQL still use the existing physical-rowid/late-fetch
  route. Dedupe retains its previous position, QUALIFY and cache behavior. This follows L27's
  explicit width exception for the generic SQL fallback.
- **SPL21-R2 (P2): FIXED.** An undeduped relation's statistics identity stays on the original
  unnumbered target and filters. SQL target lead parameters are retained for this identity;
  physical-cache execution and its result-cache key bind only the parameters its SQL uses.
  Direct statistics and page execution have separate parameter lists. The filtered analysis
  consumer still removes SQL lead parameters when dedupe executes a cached projection.
  Sorting/paging no longer changes the count/null cache identity.

The orchestrator explicitly approved extracting the unchanged user-sort validation/SQL-term
construction into `relation/builder/sorts.rs`. The builder is 244 lines, the helper 21,
and the page service 215. Initial quick/core attempts caught the builder's line cap before
this extraction; the complete final runs passed. No existing assertion was weakened.
The existing exact display-SQL expectation was updated to the new all-column order.

## New regression tests

`crates/quark-core/tests/sort_sql_relations.rs`:

- `grouped_sql_sort_agrees_across_pages_find_and_export`: review's 500,000-row, 100-price
  GROUP BY/min(tag) fixture at offset 50,000, repeated on five fresh engines.
- `one_to_many_sql_sort_agrees_across_pages_find_and_export`: 500,000 source rows joined
  to two matching rows each, producing 1,000,000 records. The two rows share id and price,
  so the last output column must also participate in the tie-break.

Both compare the page against an independently spelled all-column ORDER BY, repeated direct
pages, an explicitly ready result table, three Find positions, and the corresponding slice
of an actual full CSV export. The exported row count is checked too. The display SQL must
contain the full order and no `row_number()` fallback.

`crates/quark-core/tests/sort_stats.rs`:

- `cached_dataset_sort_reuses_prewarmed_stats`
- `cached_sql_sort_reuses_prewarmed_stats`

Each prewarms the review's cache-backed public view, then reads unsorted, sorted and sorted
again. Each checks `count_queries == 1` throughout, identical count/column metadata, an actual
50% null fraction, and descending page rows. Both run with no filter and with a bound filter,
exercising the execution/statistics parameter split as well as cache reuse.

Before the fix, both SQL-relation tests failed their intended all-column page invariant,
and both statistics tests failed with count 2 instead of 1. Logs:
`/tmp/spl21-fix1-red.log`, `/tmp/spl21-fix1-red-stats.log`.
After the fix, the four focused regressions passed (2 + 2), followed by the gates below.

## Gate results

All commands used `export PATH="$HOME/.cargo/bin:$PATH"` first.

| Gate | Final result | Evidence |
|---|---|---|
| Quick gate below | PASS, exit 0; fmt, workspace/all-target clippy, 11 architecture checks, all nine exact filters | `/tmp/spl21-fix1-quick2.log` |
| `cargo test -p quark-core --locked` | PASS, exit 0; 508 passed, 0 failed, 17 ignored | `/tmp/spl21-fix1-core2.log` |
| `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py` | PASS, exit 0; 121 passed, 20 skipped | `/tmp/spl21-fix1-pytest.log` |
| Release width case | PASS, exit 0; 1 passed, 16 filtered out; 68.67 s execution | `/tmp/spl21-fix1-width.log` |
| `git diff --check` | PASS | Final working-tree check |

```sh
docs/loop/gate.sh quick \
  sorted_view_with_ties_returns_the_same_page_on_every_run \
  sorted_query_with_ties_pages_through_every_row_once \
  sorted_view_with_ties_pages_through_every_row_once \
  page_find_and_export_agree_on_a_sorted_view_with_ties \
  display_sql_of_a_sorted_view_is_a_stable_order \
  grouped_sql_sort_agrees_across_pages_find_and_export \
  one_to_many_sql_sort_agrees_across_pages_find_and_export \
  cached_dataset_sort_reuses_prewarmed_stats \
  cached_sql_sort_reuses_prewarmed_stats

cargo test -p quark-core --release --test perf_acceptance -- \
  --ignored --nocapture sorted_view_with_ties
```

## Measurements

The retained L22/L24/L26 assertions have not been changed. Release medians follow.

(a) Raw physical-rowid route timings, information only (milliseconds):

| Route / offset | Old 8 | Old 52 | Old 52/8 | Tied 8 | Tied 52 | Tied 52/8 |
|---|---:|---:|---:|---:|---:|---:|
| Dataset / 0 | 14.80 | 157.60 | 10.65 | 11.61 | 101.80 | 8.77 |
| SQL / 0 | 15.00 | 166.87 | 11.12 | 11.80 | 124.14 | 10.52 |
| Dataset / 1,000,000 | 67.38 | 473.77 | 7.03 | 35.86 | 126.85 | 3.54 |
| SQL / 1,000,000 | 62.32 | 475.91 | 7.64 | 35.17 | 131.28 | 3.73 |

(b) Tie-broken/original factors, L22 gate:

| Route / offset | Factor 8 | Factor 52 | Factor 52 / factor 8 |
|---|---:|---:|---:|
| Dataset / 0 | 0.785 | 0.646 | 0.823 |
| SQL / 0 | 0.786 | 0.744 | 0.946 |
| Dataset / 1,000,000 | 0.532 | 0.268 | 0.503 |
| SQL / 1,000,000 | 0.564 | 0.276 | 0.489 |

All relative-width factors are below L22's 1.2, all four Dataset overhead factors
are below L24's 1.5, and all eight gated tied times are below L26's 2,000 ms cap.
These fixtures use prewarmed columnar source caches, fresh filters on each request,
uncached count/null statistics, and Arrow page encoding. The baseline executes the
pre-tie-break SQL directly, as the existing harness did.

Generic SQL all-column fallback, information only under L27 (milliseconds):

| SQL shape / offset | 8 columns | 52 columns |
|---|---:|---:|
| Inner WHERE blocking projection / 0 | 20.04 | 214.98 |
| Inner WHERE blocking projection / 1,000,000 | 105.65 | 556.81 |
| GROUP BY / 0 | 232.08 | 3023.37 |
| GROUP BY / 1,000,000 | 342.28 | 3215.04 |

The additional GROUP BY/min(output) fixture keeps all 2,000,000 rows and all 8 or 52 output
columns. Its first/deep-page count, null fractions and Arrow response are timed through the
SQL route, using the shared median of five measured runs after one warm-up and fresh filter
bindings to prevent statistics/result-cache reuse. These grouped measurements are information
under L27 and have no new cap or width assertion. The 52-column grouped fixture costs about
3.0–3.2 seconds; it is outside the physical-rowid timing gates by L27's explicit exception.

## Reviewed-byte identifiers

SHA-256 of `git diff -- crates/quark-core/src crates/quark-core/tests tests/test_backend.py`:
`8f845120def6e3b2ce31d5db8458757131f4644c0352b9e6d8b371c5ee173582`.
This includes the earlier tracked candidate and this fix. Untracked implementation/test files:

| File | SHA-256 |
|---|---|
| `crates/quark-core/src/relation/builder/sorts.rs` | `12c63df76df3c63ea0973ca1fa33940998245368f3d345dec1b89dfac873a381` |
| `crates/quark-core/tests/sort_sql_relations.rs` | `19ac3be7fabf5849ff5820f5438e341a29a0634539862320b8c011ce5b1d6207` |
| `crates/quark-core/tests/sort_stats.rs` | `5917de60016c910b24164ce42e9ef73de64413b614eef2ca58ccc923a61d2538` |
| `crates/quark-core/tests/perf_acceptance/sorted.rs` | `acde716a1ad2e2fdd46eb3849b803a3e3d1b525ddcf1868449d7104cbba7ebbf` |

The original `sort_ties.rs` and `sort_positions.rs` retain the review's exact hashes:
`980a942dc059a9a01ce2ec7d666cfd7f1d3a514fc9e5cadbf8aa3cd55d345924` and
`1475b6817332393be9d2b412bb5eeea59e9f4e0fc1a92fbacc23cc26a089adb6`, respectively.

## Limits

The requested Rust backend gates were run. Python backend pytest, frontend checks, and live
source-replacement/workbook timing were not rerun for this fix. This worker committed nothing,
started no agents, and did not access Linear, remotes or credentials. No claim is made that
the generic all-column SQL fallback has width-independent cost.
