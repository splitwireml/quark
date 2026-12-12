# SPL-22 T4, deferred null fractions: measure first, then failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 3, option 3b, and T4;
- ledger rows L83, L85 and L94, which are binding. L94 says measure first.

**Step 1, measure.** Now that T1 to T3 are in (HEAD `1fd2d12`), time each T4 perf case at 8 and 52 columns, using the interleaved median of 7. Above all: `deduped_view_with_nulls_…` on `sku` and on `grp`, and a page that keeps more than 100 rows over cached NULLs. Record the ratios and the absolute times.
- **If every case is at 1.5× or under and 300 ms or under:** stop. Write the numbers in the report and send `hc send t1ct "spl22-t4-tests: measured, T4 not needed: <numbers>"`. Change nothing.
- **Otherwise:** go on to step 2.

**Step 2:** write the plan's T4 red tests exactly as listed, backend and frontend. Change no production logic.

**Report** `docs/loop/reports/spl22-t4-tests.md`.
