# SPL-24 T1: review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L106 (binding) and `docs/loop/reports/spl24-t1-review.md`.

**Task:** make the fixes L106 lists, and nothing else.
1. **P2-1:** add a test. An undeduped page sorted by `grp`, over a fixture with more than 100k rows and NULLs, returns `null_fraction: null` for its nullable columns, and 0.0 for the NULL-free ones. Then `/sql/null-fractions` (or the dataset follow-up) returns the exact fractions, equal to an inline measurement. Reuse the `deferred_fractions` helpers.
2. **P2-2:** change the guard View in `source_null_fractions.rs` to `SELECT id, k, n, NULLIF(price, 0) AS price FROM (SELECT * FROM main.t) AS mutation_source`, and assert that a source profile ran (a QueryLog query starting `SELECT count(*), count(`). Prove it's no longer vacuous: point the source profile at the raw cache table in a scratch edit, see it fail, then revert.
3. **P2-3:** on one engine, request two different filters and assert exactly one source-profile query. Prove it with the review's mutation (no-op the source insert): it must fail, then revert.
4. **P3-1:** remove the unused `_request` parameter from `stats::load` and its two call sites in `service.rs`.
5. Add one line on P3-2 to `docs/perf/spl24-plan.md` under Parked.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl24-t1-code.md`, plus the new tests;
- `cargo test -p quark-core --locked --test source_null_fractions --test sort_stats --test deferred_fractions`.

**Report** `docs/loop/reports/spl24-t1-fix.md`, including both mutation results.
