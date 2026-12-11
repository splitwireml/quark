# SPL-25 locks, step 5: fix round 1

Read `docs/loop/briefs/_rules.md` first, then the review at `docs/loop/reports/spl25-locks-review.md`.

**Task:** fix finding **R1 (P1)**: `catalog_free_during` in `crates/quark-core/src/runtime/state/fixtures.rs` joins threads without a bound, so a real deadlock hangs instead of failing.

Bound the action's completion and the probe's as well as arrival at the pause. Release the pause on every failure path. Never join a thread that hasn't finished: use completion channels or a deadline on `JoinHandle::is_finished()`, and leak a stuck thread after failing. Keep the lock assertions and the panic messages as they are.

Then prove it, using temporary mutations that you revert afterwards:
- (a) an action that never reaches the pause point fails within the bound;
- (b) an action that stalls after release fails within the bound.

Put the bound in a constant, so (a) and (b) can be shown fast without slowing the suite. Do not touch production code.

**Gate:** `docs/loop/gate.sh quick catalog_is_free_while register_source source_path runtime::state::tests`.

**Report** `docs/loop/reports/spl25-locks-fix1.md`: the change, the timings and output of the (a) and (b) mutation runs, and the gate tail.
