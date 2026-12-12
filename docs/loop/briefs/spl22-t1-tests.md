# SPL-22 T1, allowlist the six macros: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: section 2, Case 2 in section 3, and T1 in section 4;
- ledger rows L83 and L85, which are binding.

**Task:** write the T1 red tests exactly as the plan lists them; change no production logic.
- The route test: each macro's formula View takes the rowid route (`WHERE rowid IN (`) and returns the same rows as the numbering path.
- The tests that must stay generic: `geomean`, `generate_subscripts`, `ago`, and a same-named macro in an attached catalog.
- A perf width case at most 1.5× and at most 300 ms, behind the harness's environment switch (L85, Q1), and a 2M parity case.

The analysis left an uncommitted harness (`perf_acceptance/spl22_baseline.rs`, the NULL fixture, a `mod` line in `main.rs`, and `pub(super)` columns in `dedupe.rs`). Keep whatever T1 to T4 need, and drop the rest, including the EXPLAIN diagnostic, unless a later task uses it.

**Gate list:** the cargo filters. The perf case needs a command and the environment variable.

**Report** `docs/loop/reports/spl22-t1-tests.md`.
