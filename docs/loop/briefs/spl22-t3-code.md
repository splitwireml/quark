# SPL-22 T3, `dynamic_or_filter_threshold` = 1000: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 3, option 3a, and T3;
- ledger rows L85 and L92, which are binding;
- `docs/loop/reports/spl22-t3-tests.md`.

**Task:** set `dynamic_or_filter_threshold = 1000` in `dirs.rs::duckdb_config` (or wherever every connection opener picks up config), so the threshold survives `lock_configuration` on every engine. Make the red tests pass without weakening them.

Tie 1000 to `MAX_PAGE_SIZE` if one constant can serve both. Otherwise use a named constant with a comment saying why.

If the NULL width case stays above 1.5× after the setting, don't tune the test: report the numbers. T4 covers the rest of the null-fraction cost.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the width cases with `QUARK_PERF_WIDTH=ratio`;
- `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl22-t3-code.md`, with before and after timings.
