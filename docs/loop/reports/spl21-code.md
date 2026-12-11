# SPL-21 sort ties, step 2: code

**PASS.** The five binding correctness tests, quick gate, full core suite, both backend pytest
runs, and the release width case pass. L22, L23 and L24 are applied.

## Approach and scope

`build_with_rowid` appends one hidden, collision-safe position after all user sort terms, reusing
`dedupe::position` and the existing `dedupe::cached` helper unchanged. The ordered query and
reported display SQL both receive that final ascending term; the hidden column is excluded from
results. Filters run before numbering. Unsorted queries and dedupe selection retain their behavior.

For physical dataset tables, the position is DuckDB's physical `rowid`. Cached datasets and
recognized row-wise SQL projections use the columnar cache's rowid. Their page query sorts the
narrow rowids with the user's sort fields, applies LIMIT/OFFSET, then fetches only the kept payload
rows. The tie-break uses one integer regardless of relation width, without comparing or hashing
all payload columns. Existing costs of scanning/counting wide payloads remain visible below.

Targets without an available physical rowid use the existing `row_number() OVER ()` position.
A real user column named `rowid` also takes this fallback, since it shadows the pseudo-column.
Display SQL numbers the public, filtered source, keeping it independent of internal cache names.
The numbered fallback still carries wide payloads; its absolute cost is reported separately below.
This report does not claim that fallback or plain sorting as a whole is width-independent.

The orchestrator explicitly approved extending production scope to `relation/target.rs`,
`features/pages/service.rs`, and `relation/filtered.rs` for rowid resolution. The resolver's new
sort flag leaves dedupe resolution unchanged, including its previous physical-table fallback.
Plain statistics relations exclude the hidden position, and the existing extra source-profile
query remains limited to dedupe, preserving statistics reuse and one count query for plain pages.

L23 changes the shared pytest assertion to contain the user's ORDER BY and updates the display
SQL string in the page-service unit test. Result-cache tests now derive their key through actual
resolution/building instead of the obsolete hard-coded SQL; their source-mutation and cached-row
assertions are retained. Two added integration tests cover physical rowids, deleted-row gaps,
two user sort terms, case-insensitive position-name collisions, display agreement, and a real
user `rowid` column. The five tester-owned tests are unchanged. Other workers' changes are preserved.

## Release measurement

Command:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p quark-core --release --test perf_acceptance -- --ignored --nocapture sorted_view_with_ties
```

Rustup's 1.97.1 toolchain; default DuckDB threads. The existing 2M-row fixtures have 8 or 52 columns
(30 VARCHAR at 52), with 50 `grp` values. Each timing is the median of five after a warm-up.
Every route request has a fresh filter, so no response/result table serves the timed page.

The untie-broken baseline runs the original SQL directly: describe, uncached count/null-fraction
aggregates, then the user's ORDER BY with LIMIT/OFFSET, and Arrow serialization. It omits route
resolution, HTTP and response-metadata overhead, making the bound conservative for the new route.
The tied timings run the actual dataset service or `/sql` HTTP route. No production test toggle
or new dependency was added.

### (a) Raw width figures, information only

Times in milliseconds; width ratios are 52 columns / 8 columns. The old absolute 1.5x width
criterion is informational, as L22 requires.

| Route / offset | Original 8 | Original 52 | Original width ratio | Tied 8 | Tied 52 | Tied width ratio |
|---|---:|---:|---:|---:|---:|---:|
| Dataset / 0 | 15.39 | 164.99 | 10.72x | 12.00 | 106.39 | 8.86x |
| `/sql` / 0 | 15.10 | 162.79 | 10.78x | 11.82 | 109.47 | 9.26x |
| Dataset / 1,000,000 | 67.74 | 493.25 | 7.28x | 35.36 | 132.10 | 3.74x |
| `/sql` / 1,000,000 | 63.06 | 486.95 | 7.72x | 35.89 | 139.23 | 3.88x |

### (b) Relative tie-break cost, the L22 gate

Each width's factor is tied time / original time. The final column must be <=1.2x.

| Route / offset | Factor at 8 | Factor at 52 | Factor 52 / factor 8 | L22 |
|---|---:|---:|---:|---|
| Dataset / 0 | 0.780x | 0.645x | 0.827x | PASS |
| `/sql` / 0 | 0.783x | 0.672x | 0.859x | PASS |
| Dataset / 1,000,000 | 0.522x | 0.268x | 0.513x | PASS |
| `/sql` / 1,000,000 | 0.569x | 0.286x | 0.502x | PASS |

**L24: PASS.** All four dataset factors are <=1.5x; the largest is 0.780x. All eight tied route
measurements are below 2,000ms; the largest is 139.23ms. Per the orchestrator's clarification,
this uncached width case retains its 2,000ms cap; section 9's other page caps apply only to the
cases they already define, including cached paging during export.

### SQL without cache rowids: absolute fallback cost

An extra row-preserving `WHERE id >= 0` in the source SQL rejects the cache-projection classifier,
so these are actual no-rowid SQL requests using the numbered position. They keep all 2M rows.
These additional measurements are informational, separately reporting the fallback cost per L24.

| Offset | 8 columns, ms | 52 columns, ms |
|---|---:|---:|
| 0 | 56.13 | 645.07 |
| 1,000,000 | 183.27 | 1,528.79 |

The wide deep-page fallback remains substantially slower than the 139.23ms cached SQL route.

## Gates and evidence

The prescribed quick gate was run with every exact filter:

```sh
docs/loop/gate.sh quick \
  sorted_view_with_ties_returns_the_same_page_on_every_run \
  sorted_query_with_ties_pages_through_every_row_once \
  sorted_view_with_ties_pages_through_every_row_once \
  page_find_and_export_agree_on_a_sorted_view_with_ties \
  display_sql_of_a_sorted_view_is_a_stable_order
```

| Check | Final result |
|---|---|
| Quick gate: fmt, workspace/all-target clippy with `-D warnings`, architecture, five exact filters | PASS; 11 architecture tests and all five filters pass |
| Additional quick filters `dataset_sort_uses_physical_positions_and_preserves_colliding_columns`, `dataset_sort_with_a_user_rowid_uses_the_fallback_position` | PASS; both also pass in the final full core suite |
| `cargo test -p quark-core --locked` | PASS; 504 passed, 0 failed, 17 ignored |
| `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py` | PASS; 121 passed, 20 skipped, 16.42s |
| `uv run pytest -q tests/test_backend.py` | PASS; 137 passed, 4 skipped, 13.47s |
| Release width command above | PASS; 1 passed, 16 filtered out, 35.41s after build |
| `git diff --check` | PASS |

Development-run results are retained here for completeness:

- Initial numbered-only correctness smoke: all five tests PASS (2.82s).
- First release width run: FAIL solely on the numbered wide `/sql` deep-page cap, 2,004.12ms
  against 2,000ms; all L22/L24 ratio checks passed. Enabling the already-supported cached SQL
  projection rowids removed this avoidable numbered route. The final measured route is 139.23ms.
- Initial quick gate with the five binding and two added filters: PASS. The prescribed quick
  gate also passed before and after the statistics/result-cache corrections.
- First full core run: FAIL, 453 passed / 8 failed. Three failures exposed changed statistics
  identity/an extra source count; five result-cache tests still used the old SQL key. The builder
  now keeps plain statistics relations unnumbered, the extra source-profile query stays dedupe-only,
  and the test helper derives current keys. All eight pass in the final full core run.

Temporary full logs: `/tmp/spl21-gate-recheck.log`, `/tmp/spl21-core-final.log`,
`/tmp/spl21-pytest-rust.log`, `/tmp/spl21-pytest-python.log`, `/tmp/spl21-width-final.log`.
Earlier runs: `/tmp/spl21-smoke.log`, `/tmp/spl21-gate.log`, `/tmp/spl21-gate-final.log`,
`/tmp/spl21-core.log`, `/tmp/spl21-width.log`.
