# SPL-22 T1 tests: allowlist the six macros (red)

spl22-t1-tests, 2026-12-12. No production code changed.

## Tests

**`crates/quark-core/tests/macro_routes.rs`** (new, in-memory engine with an attached `cache_<hash>`, as in `sort_stats.rs`; numbering path is a no-op `LIMIT`, as in `dedupe_parity.rs`):

| Test | Now | After T1 |
|--|--|--|
| `six_macro_formulas_take_the_rowid_route_and_keep_the_numbered_rows`: each macro's formula View builds `WHERE rowid IN (`, and four deduped pages (grp/price, sku/tied qty p1 and p20, key on the formula column) equal the numbering path's | **red**: `generic route: [all six]`. The page equality already holds. | green |
| `a_same_named_macro_in_an_attached_catalog_keeps_the_view_generic`: `other.main.fdiv` / `other.main.nullif` keep those generic; unshadowed `fmod` still takes rowid (guards against a blunt fail-closed) | **red** on the `fmod` line | green |
| `aggregate_unnesting_and_volatile_macros_stay_generic`: `geomean`, `weighted_avg`, `generate_subscripts`, `ago` | green (guard) | green |
| `expanded_macro_bodies_already_take_the_rowid_route`: control, the macro bodies written out | green (proves only the macro check differs) | green |

**`crates/quark-core/tests/perf_acceptance/macros.rs`** (new):
- `macro_formula_views_cost_the_same_at_8_and_52_columns`: `/sql` count and first page for each macro formula, dedupe `grp`, via the existing `add_width_case` (count ≤ 100 ms, page ≤ 300 ms, 52/8 ≤ 1.5×). Not `#[ignore]`; behind the new harness switch `QUARK_PERF_WIDTH` (in `main.rs`, `widths()`): unset → skips and passes; `ratio` → only the 1.5× rows are enforced (L85 Q1, for CI); any other value → caps too (the brief's 300 ms). **Red now:** pages 430–723 → 2,883–3,257 ms, every "within 1.5x" missed.
- `macro_formula_views_keep_the_same_rows_on_the_fast_and_the_numbering_path` (`#[ignore]`, 2M parity, like SPL-13's): asserts the rowid route first, then page equality. **Red now:** fails on `nullif`'s route assert.

## Gate list

```
docs/loop/gate.sh quick six_macro_formulas_take_the_rowid_route expanded_macro_bodies_already_take_the_rowid_route aggregate_unnesting_and_volatile_macros_stay_generic a_same_named_macro_in_an_attached_catalog
```

Perf (about 2.5 min red, mostly fixture build; debug):

```
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
QUARK_PERF_WIDTH=all cargo test -p quark-core --test perf_acceptance macro_formula -- --include-ignored --nocapture --test-threads 1
```

(`QUARK_PERF_WIDTH=ratio` for the CI ratio-only mode.)

## Harness cleanup (uncommitted analysis files)

- Kept `spl22_baseline.rs` cases 1–3 (record-only re-measure; NULL fixture is needed by T3/T4, cell-edit helper by T2). **Dropped** the EXPLAIN diagnostic (`spl22_case3_explain`, `explain`, `page_sql`).
- Kept `mod spl22_baseline;` and `pub(super) columns` in `dedupe.rs`. Made `mutation_sql`, `deduped`, `above`, `add_width_case`, `GROUPS` (dedupe.rs) and `assert_same_pages`, `fast_and_numbered` (dedupe_parity.rs) `pub(super)` for reuse. Added `mod macros;`, `Widths`/`widths()` and a header line in `main.rs`.
- fmt, clippy `--tests` and the architecture test pass.

## Findings for the orchestrator

1. **`list_append` with a list literal stays generic after T1.** `[x]` parses as `main.list_value` (schema `"main"`), and `row_wise` rejects any FUNCTION with a non-empty schema. The plan's baseline formula `list_append(["qty"], "grp")` therefore won't reach 90 ms from the allowlist alone. The tests use `list_append(string_split("sku", '-'), …)` so T1 stays as scoped. Accepting `main.list_value` (the bracket literal) is a separate, small classifier change: your call whether T1 takes it.
2. **Switch semantics are a default I chose:** `ratio` = ratio only (L85 Q1), anything else = caps as well. No CI workflow was changed; wiring `QUARK_PERF_WIDTH=ratio` into macOS CI is left for whoever owns CI.
3. `spl22_baseline.rs` case 2 still uses the list literal, so after T1 it will still report `list_append` as generic. That's expected, per finding 1.
