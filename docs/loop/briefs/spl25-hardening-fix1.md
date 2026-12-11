# SPL-25 test hardening, step 5: fix round 1

Read `docs/loop/briefs/_rules.md` first, then the review at `docs/loop/reports/spl25-hardening-review.md` (findings R1 and R2, both P2) and `docs/loop/reports/spl25-hardening-code.md`.

**R1:** give `panic_does_not_wedge_the_engine` a stable engine, so the follow-up always reaches the poisoned primary. For example, stop the columnar worker before the first engine opens, or use a source that queues no import. Verify that M1, and M1 plus M1b, still fail. Also insert a delay between the two requests and verify again.

**R2:** before `dropped_request_frees_only_its_reader` treats the pool as saturated, establish that all N slow queries really hold a reader:
- use a bounded acknowledgement if one can be observed without production changes (an existing public metric, or something test-owned);
- if it needs a production seam, prefer a tiny one that compiles to nothing outside tests or a test feature. If even that is not clean, stop, write the trade-off in your report, and leave R2 open: don't widen scope.

Keep CI headroom in every bound. Revert all mutations.

**Gate:** `docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader`.

**Report** `docs/loop/reports/spl25-hardening-fix1.md`: each finding as fixed or open (with the reason), the mutation evidence, and the gate tail.
