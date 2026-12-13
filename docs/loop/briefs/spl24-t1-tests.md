# SPL-24 T1, rowid-route pages skip NULL-free source columns: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: §1 leads, R1, and T1;
- ledger rows L104 and L105, which are binding;
- the SPL-22 width harness in `crates/quark-core/tests/perf_acceptance/` (`QUARK_PERF_WIDTH`, the CI filter `the_same_at_8_and_52_columns`, and the guard that counts width cases).

**Task:** write T1's red tests exactly as the plan lists them; change no production logic.
- On the NULL fixture, the fractions on a sorted, undeduped page (dataset route and `/sql`) match today's values. A NULL-free column is reported as 0.0 without being measured: show it with `count_queries` or the captured SQL.
- A row-wise View that redefines a column under its own name (`NULLIF(price, 0) AS price`) still measures that column, and its fraction is right.
- Perf, `#[ignore]`, idle on this Mac in the perf profile: sorted dataset and `/sql` pages at 52 columns with no NULLs are at most 30 ms each, and at most 2× the 8-column page.
- CI: the same 52/8 ratio (at most 2×) in debug, behind `QUARK_PERF_WIDTH`, named so the CI filter and its guard pick it up.

Confirm each test fails today for the right reason, not a setup error.

**Gate list:** the cargo filters and the perf commands, for the code and review workers.

**Report** `docs/loop/reports/spl24-t1-tests.md`.
