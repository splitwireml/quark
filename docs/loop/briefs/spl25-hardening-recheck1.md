# SPL-25 test hardening, step 5: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report. You may read anything in the repo.

You are the same reviewer role as `docs/loop/reports/spl25-hardening-review.md`, run as a fresh instance. Read that review, then the fix report `docs/loop/reports/spl25-hardening-fix1.md`.

1. Check that R1 and R2 are fixed in the current uncommitted diff.
2. Look again at the full `git diff` for anything the fix introduced. Pay attention to:
   - the temp-file acknowledgements (cleanup, parallel test runs, CI on Windows paths);
   - the stopped columnar worker (whether it leaks into other tests);
   - timing headroom on slow CI runners.

Run `docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader`.

**Report** `docs/loop/reports/spl25-hardening-recheck1.md`: R1 and R2 each marked `fixed` or `open`, any new findings ranked P0, P1 or P2, the gate result, and a verdict: `ship` or `fix`.
