# SPL-25 test hardening, step 4: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only**: do not edit any file except your report. You may read anything in the repo.

**Scope:** the uncommitted diff (`git diff`). It is test-only hardening of `panic_does_not_wedge_the_engine`, `cache_locks_are_free_while_a_page_runs` and `dropped_request_frees_only_its_reader`, plus any shared watchdog helper. Context: `docs/loop/reports/spl25-hardening-tests.md` (the red evidence, mutations M1, M1b, M2, M3) and `spl25-hardening-code.md`.

Look for:
1. Any path that can still hang, including runtime teardown, leaked threads and blocking tasks.
2. Tests that would still pass under M1, M1b, M2 or M3, or under a plausible variant of them.
3. Flakiness: timing bounds too tight for a loaded CI runner. Ubuntu, Windows and macOS runners are slower than this Mac.
4. Production code touched without need.
5. Helper duplication, or over-engineering.

Run `docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader`.

**Report** `docs/loop/reports/spl25-hardening-review.md`: ranked findings (P0, P1 or P2, each with an ID, file:line, a failure scenario and a fix), the gate result, and a verdict: `ship` or `fix`.
