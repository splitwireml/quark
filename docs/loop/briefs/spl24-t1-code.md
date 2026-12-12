# SPL-24 T1, rowid-route pages skip NULL-free source columns: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R1 and T1;
- ledger rows L104 and L105, which are binding;
- `docs/loop/reports/spl24-t1-tests.md`, including its notes for you.

**Task:** in `pages/service/stats.rs` (around lines 38-41), build `source` (the cached `source_stats`) whenever `resolved.rowid_table` is set, not only for deduped requests, so `compute_stats` skips columns whose source fraction is 0.0. Make the red tests pass without weakening them.
- A View column that redefines a source column under the same name must still be measured (the green guard test). If the existing source mapping can't tell a passthrough column from a redefined one, find out how the dedupe path already handles it and reuse that; don't invent a second mechanism.
- Keep `sort_stats.rs` green, and keep `deferred_fractions` green.
- Python parity: the reported fractions are unchanged, so nothing changes in `backend/app.py`.

**Gate:** every command in the report's gate list, except the perf-profile ones. Then `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t1-code.md`, with before and after debug timings for the width case.
