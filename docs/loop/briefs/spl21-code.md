# SPL-21 sort ties, step 2: code

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl21-tests.md`, then ledger rows L22 and L23 in `docs/loop/ledger.md`. They are binding.

**Task:** make plain sorts deterministic, so the five tests in `crates/quark-core/tests/sort_ties.rs` pass.
- Add a cheap, stable tie-break after the user's sorts in `build_with_rowid` (`crates/quark-core/src/relation/builder.rs`), for the ordered query and for the display SQL both.
- Reuse what dedupe uses where you can: the rowid cache route (`dedupe::cached`), or `dedupe::position`.
- Avoid anything whose cost grows with the number of columns. A `row_number() OVER ()` over a wide relation materializes every column; measure before relying on it.
- Targets with no rowid cache (SQL Views) need a stable key too. The tests cover `Target::Sql`.

**Width (L22):** reword `perf_acceptance/sorted.rs::sorted_view_with_ties_costs_the_same_at_8_and_52_columns` to option (b): for each case, the ratio of tie-broken to untie-broken time at 52 columns is at most 1.2× that ratio at 8 columns. Keep the 2,000 ms cap. To measure the "untie-broken" baseline, use a test-only toggle, or run today's SQL text directly. Report both raw tables: the (a) figures as information, the (b) figures as the gate.

**Shared pytest (L23):** at `tests/test_backend.py:822`, change "ends with `ORDER BY "total" DESC`" to "contains it". Update the exact-string unit test at `features/pages/service/tests.rs:317` to the new display SQL.

**Gate:**
```
docs/loop/gate.sh quick sorted_view_with_ties_returns_the_same_page_on_every_run sorted_query_with_ties_pages_through_every_row_once sorted_view_with_ties_pages_through_every_row_once page_find_and_export_agree_on_a_sorted_view_with_ties display_sql_of_a_sorted_view_is_a_stable_order
```
Then:
- `cargo test -p quark-core --locked`, because the builder touches everything;
- `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py`;
- `uv run pytest -q tests/test_backend.py`;
- the width case: `cargo test -p quark-core --release --test perf_acceptance -- --ignored --nocapture sorted_view_with_ties`.

**Report** `docs/loop/reports/spl21-code.md`: the approach and why it doesn't grow with width, the (a) and (b) tables, and every gate result.
