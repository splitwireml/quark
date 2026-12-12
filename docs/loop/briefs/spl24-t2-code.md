# SPL-24 T2, late rowid fetch for filtered, unsorted pages: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R2 and T2;
- ledger rows L104, L105 and L106, which are binding;
- `docs/loop/reports/spl24-t2-tests.md`, including its notes for you.

**Task:**
- In `relation/target.rs` (about line 68), also give filtered requests a `rowid_table`.
- In `builder.rs` (about line 180), send filtered, unsorted, undeduped requests to `SELECT <cols> FROM <cache> WHERE rowid IN (SELECT rowid FROM <cache> WHERE <filters> LIMIT ? OFFSET ?) ORDER BY rowid`, keeping `LIMIT ? OFFSET ?` as bound parameters in one page query.
- Reuse the dedupe and sort rowid machinery (`dedupe::cached` and its helpers). Don't build a parallel one.

Make the red tests pass without weakening them.
- **Rows must match the plain path exactly,** including order. A cache's rowid order is its insertion order; if any target can break that, keep it on the plain path.
- **Keep on the plain path:** live sources (no cache), sources with a real `rowid` column, and Views that aren't row-wise.
- **Expected side effect, accepted:** filtered pages now also get T1's source profile, and pages over 100k rows defer their nullable fractions (L106, Q5). Keep `deferred_fractions`, `source_null_fractions` and `sort_stats` green. Say in the report which filtered pages now defer.
- **Python parity:** rows and order are unchanged, so nothing changes in `backend/app.py`.

**Gate:**
- every command in the tests report's gate list, except the perf-profile ones;
- `cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions`;
- then `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t2-code.md`, with before and after debug timings for the width case and the reshape deep page.
