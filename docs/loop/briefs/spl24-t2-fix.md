# SPL-24 T2: review fix

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L107 (binding) and `docs/loop/reports/spl24-t2-review.md`.

**Task:** fix P1-1 as L107 says, and nothing else.
- In `build_with_rowid` (`relation/builder.rs`), when the request has no sorts and no dedupe, keep `display` as the plain `SELECT * FROM (SELECT * FROM {display_table}{where_shown})`, the same as before T2 and as Python. Only `ordered`, `page` and `kept` take the rowid route.
- Add a test, in `tests/late_rowid_fetch.rs`: a filtered, unsorted page on the dataset and on `/sql` returns that plain `sql`, with no `row_number` and no `__quark_position`. Running that `sql` with `LIMIT 100 OFFSET n` returns the page's rows.
- Prove the test isn't vacuous: revert your fix in a scratch edit, see it fail, then restore the fix.
- Sorted and deduped requests keep the numbered display. Show that with an existing test or one assertion.

**Gate:**
- `docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path` plus your new test's name;
- `cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions`;
- `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance filtered_deep_page_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1`.

**Report** `docs/loop/reports/spl24-t2-fix.md`, including the mutation result.
