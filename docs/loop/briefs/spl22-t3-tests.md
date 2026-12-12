# SPL-22 T3, `dynamic_or_filter_threshold` = 1000: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 3, option 3a, and T3;
- ledger rows L85 and L92, which are binding.

**Task:** write the T3 red tests exactly as the plan lists them; change no production logic.
- The node, mount, join and import connections each report a threshold of 1000 after lockdown.
- A perf case: the NULL-fixture fetch at 8 and 52 columns stays within 1.5×, behind `QUARK_PERF_WIDTH`, with a name the CI filter matches (`the_same_at_8_and_52_columns`). Make sure the P2-4 guard counts it too.

**Gate list:** the cargo filters and the perf command.

**Report** `docs/loop/reports/spl22-t3-tests.md`.
