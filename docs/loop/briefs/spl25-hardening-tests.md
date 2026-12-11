# SPL-25 test hardening, step 1: red evidence

Read `docs/loop/briefs/_rules.md` first. Context: deviation items 46 and 47 in `docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md`, and SPL-25's PR #9 review P2.

Three existing tests are weak:
1. **#46** `panic_does_not_wedge_the_engine` (`crates/quark-core/src/features/pages/routes/tests.rs:193`) hangs instead of failing when the regression it guards comes back.
2. **PR #9 P2** `cache_locks_are_free_while_a_page_runs` (`features/pages/service/tests/results.rs:285`) hangs on a permanent deadlock instead of failing.
3. **#47** `dropped_request_frees_only_its_reader` (`crates/quark-core/tests/read_pool.rs:152`) proves "frees" only when `reader_count()` is 2. This Mac has 10 cores, so here it proves only that the interrupt reaches the right reader.

**Task:** for each test, produce red evidence by temporary mutation of the production code it guards:
- for 1 and 2, the mutated code makes the test **hang**: show it passes a 60 s `timeout` instead of failing;
- for 3, the mutated code, which doesn't free the reader, still **passes** on this 10-core Mac.

Record each mutation as an exact diff in your report, then revert every mutation. Don't fix the tests: the code worker does that next.

The new helper `catalog_free_during` in `crates/quark-core/src/runtime/state/fixtures.rs` already bounds thread completion. Note in the report whether it, or a small shared watchdog, could serve 1 and 2.

**Report** `docs/loop/reports/spl25-hardening-tests.md`: the three mutations (diffs), the observed hang or false pass with timings, the suggested approach for each, and the **gate list** (test-name filters).
