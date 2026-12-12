# SPL-24 T9, defer null fractions on unsorted filtered pages: tests, then measure

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R1 and T9 (re-scoped by L106);
- ledger rows L106, L107 and L118, which are binding;
- `docs/loop/reports/spl24-t2-code.md`, the section "Accepted source-profile and deferral effect".

**Task:** write T9's tests; change no production logic. Then run them against HEAD.
- **Pending, then exact:** on the SPL-22 NULL fixture (2M rows), a filtered, unsorted, undeduped page on the dataset and on `/sql` returns `null_fraction: null` for nullable columns and 0.0 for NULL-free ones. The follow-up then returns exact fractions equal to an inline measurement. Reuse the `deferred_fractions` helpers, and skip any case that test file already covers.
- **Bounds (L83):** a target at or under 100k rows, or a result with 100 or fewer matches, stays inline.
- **Perf, CI ratio:** the filtered, unsorted page on the 52-column NULL fixture costs at most 2× the 8-column one, in debug, behind `QUARK_PERF_WIDTH`, named for the CI filter. Bump the guard count.
- **Perf, `#[ignore]`:** that 52-column page is at most 30 ms in the perf profile. Build it once only if the debug figure is near 30 ms; otherwise give the debug figure.

**Report** `docs/loop/reports/spl24-t9-tests.md`: for each test, green or red against HEAD, and why. If everything is green, say "T9 is covered by T1 and T2". The gate list goes in the report too.
