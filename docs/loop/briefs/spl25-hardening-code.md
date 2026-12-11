# SPL-25 test hardening, step 2: code

Read `docs/loop/briefs/_rules.md` first, then the red evidence at `docs/loop/reports/spl25-hardening-tests.md`. It holds the exact mutations M1, M1b, M2 and M3, the observed hangs and false passes, and a suggested approach for each.

**Task:** harden the three tests so each mutation makes its test **fail within a bound**, never hang and never pass:
1. `panic_does_not_wedge_the_engine`:
   - the follow-up must actually lock `primary` (for example, the SQL route), so M1 alone fails;
   - bound it so M1 plus M1b fails, not hangs. Watch the `spawn_blocking` teardown caveat in the report.
2. `cache_locks_are_free_while_a_page_runs`: a whole-test watchdog, so M2 fails within the bound.
3. `dropped_request_frees_only_its_reader`: it must prove "frees" for any `reader_count()`, including 4 on this Mac, so M3 fails.

Reuse the bounded-thread pattern from `catalog_free_during` (`runtime/state/fixtures.rs`). Extract a small shared helper only if two or more tests use it.

Test code only: change production code only if a test can't otherwise reach the lock, and then say why.

**Prove it:** apply each mutation temporarily and show the hardened test fails, with timings. Then revert every mutation. For a watchdog, kill the prebuilt test binary itself, not a pipe (see the report's note).

**Gate:** `docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader`.

**Report** `docs/loop/reports/spl25-hardening-code.md`: the changes, the mutation runs (fail plus timing), and the gate tail.
