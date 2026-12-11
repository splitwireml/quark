# SPL-25 locks, step 5: recheck round 1

Verdict: **ship**. R1: **fixed**. No new P0, P1 or P2 findings.

Reviewed the current uncommitted `git diff` against `b3c520413d66566b35d4f513d0b5ac6fa25ee419` on `rust-desktop/macos-backlog`, after reading the worker rules, original review and fix report. This worker changed only this report. No source/test mutations, additional agents, commits, pushes or external service changes were made.

## R1 — fixed

The joins identified by R1 in `crates/quark-core/src/runtime/state/fixtures.rs` are now guarded by completion checks. The failure paths release the pause before failing:

| Failure path | Current evidence and outcome |
| --- | --- |
| Action never reaches the pause, or exits/panics before reaching it | Lines 163–166 use `recv_timeout(CATALOG_WAIT)`, drop the release sender first, and join only when `handle.is_finished()` is true. An unfinished action is detached during unwinding; the original failure message is reached. |
| Catalog remains locked during the pause | Lines 174–175 bound the observation to `LOCK_PROBE` and disconnect the release channel regardless of whether the observation succeeded. If the threads complete, the helper returns `free == false` and the existing caller assertion fails. |
| Action stalls after release | Lines 177–182 poll completion against a deadline before joining. On expiry, the action assertion panics and both unfinished handles can drop without joining. |
| Probe remains blocked after release | Lines 183–187 use the same completion deadline for the probe; no second 60-second completion budget is added. The probe is joined only after completion is observed. |
| Action/probe panics after arrival | The release sender has already been dropped before either completion check or join. A completed thread's panic propagates through `join().unwrap()`; the other handle is detached if unfinished. |
| Parent unwinds while setting up the probe, including probe-spawn failure | The sole release sender is a local owned value and drops on unwind, disconnecting the receiver. Dropping a join handle does not wait for its thread. |

`thread_finished` at lines 132–139 checks `is_finished()` and the deadline on every poll, sleeping only 1 ms between polls. The pause receiver itself is bounded at line 158 and treats channel disconnection as release. No unconditional join of an unfinished action or probe remains in this helper.

The configured budgets are 60 seconds for arrival, 2 seconds for the catalog observation, and one shared 60-second completion deadline after release: at most 122 seconds across those phases, plus scheduling overhead. This is a failure bound for the helper's waits, not a guarantee that a detached deadlocked thread has released its resources. Those resources can remain owned until the test process exits.

For the original concrete regression (omitting `drop(catalog)` before registration's revalidation), the queue-import case now reaches the arrival-timeout panic instead of joining the self-deadlocked action. The workspace-drop case releases the pause and reaches the action-completion timeout instead of hanging in its join. These are independently checked control-flow conclusions; no mutation was applied during this read-only recheck.

## Full-diff recheck

Inspected every hunk of `git diff`, including production lock scopes, pause seams, source-registration race tests, the late-import completion guard and the worker-log additions. No new P0/P1/P2 failure scenario was found from the fix.

The fixture has SHA-256 `3d895fbcdc06224d870f0957bf4e7db213e2d47e642399546e410e1e3bef6262`, matching the restored candidate in the fix report. All seven other source/test files match the hashes in the original review. All eight hashes were checked again after the independent gate and remained unchanged. Thus the production changes and existing assertions reviewed previously were preserved through this fix and recheck.

The fix report's two temporary mutation runs were read as author-supplied evidence. They were not independently rerun here. The independent evidence for this recheck is current source inspection, hash comparison and the gate below.

## Independent gate

Executed directly by this reviewer with rustup first on `PATH`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick catalog_is_free_while register_source source_path runtime::state::tests
```

Exit **0**, ending with `== GATE PASSED`.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `catalog_is_free_while` | 4 passed, 0 failed |
| `register_source` | 6 passed, 0 failed |
| `source_path` | 2 passed, 0 failed |
| `runtime::state::tests` | 9 passed, 0 failed |
| Separate `git diff --check` | PASS |

Filters overlap; these are not distinct-test totals. No full suite, platform/UI run or exhaustive scheduling test was performed. CodeGraph was attempted first and reported no usable index; ordinary source inspection followed without indexing.

Final verdict: **ship**.
