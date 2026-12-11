# SPL-25 test hardening, step 5: fix round 1

Worker: `spl25-hardening-fix1`. **R1 FIXED; R2 FIXED. Requested quick gate PASS (exit 0).**

## R1 — Stable poisoned engine — FIXED

`crates/quark-core/src/features/pages/routes/tests.rs`: the app fixture calls `state.shutdown()` immediately after loading state, before any engine opens. This stops the columnar worker, so opening the CSV cannot queue an import that later evicts the poisoned engine. The existing SQL follow-up and 10-second whole-action watchdog remain intact.

Rebuilt and ran M1 and M1+M1b on both the ordinary schedule and a controlled schedule with a temporary 1.5-second Tokio sleep between the panic response and SQL follow-up. All four fail on their own with exit 101 and `the test action did not finish within 10s`. An unmutated control with the same delay passes (libtest 1.57 s). The delay was then removed.

## R2 — Acknowledge each occupied reader — FIXED

`crates/quark-core/tests/read_pool.rs`: a test-owned DuckDB table function, `reader_entered(path)`, emits one row and writes its unique temporary-file acknowledgement from its execution callback. Each of the N slow SQL requests cross joins one such invocation with the original ten-billion-row range. The callback runs inside the page's `Reader::run` / `Engine::read` work, after reader acquisition and cancellation registration; neither binding nor socket submission writes the acknowledgement.

The test waits up to 10 seconds for all N distinct acknowledgements and checks every slow socket remains pending before submitting the quick page. It then confirms that page is pending, drops exactly one slow socket, requires the queued page's successful response within a five-second client read timeout, and checks every retained slow socket remains pending. The response bound was increased from one to five seconds for CI headroom. The acknowledgement wait replaces the fixed 500 ms sleep. All state and the callback live in the integration test: no production seam, dependency, feature, unsafe code or production metric was added.

M3 now fails at the quick response read timeout after establishing the acknowledgement precondition. Its complete process exits 101 within 12.073 seconds, including the existing bounded five-second server shutdown; no external kill is needed.

## Mutation evidence and restoration

Reproducer: `/tmp/spl25-fix1-mutations.py`. Raw build/test logs, per-case diffs, timing JSON and restoration hashes: `/tmp/spl25-fix1-evidence/`. Aggregate log: `/tmp/spl25-fix1-mutations.log`.

Each case builds only the relevant target with rustup Cargo, then a Python `Popen` runs the prebuilt executable directly with output to a regular file. An external 30-second process watchdog kills and reaps that exact executable only if needed.

| Case | Exit | Process wall time | External watchdog fired |
| --- | --- | --- | --- |
| M1 | 101 | 11.077 s | no |
| M1+M1b | 101 | 10.987 s | no |
| M1-delay | 101 | 11.035 s | no |
| M1+M1b-delay | 101 | 11.068 s | no |
| baseline-delay | 0 | 2.601 s | no |
| M3 | 101 | 12.073 s | no |

The runner restores its captured byte snapshots in `finally`, including the route test's temporary delay. Verified again after the final gate:

```text
60a6788c2450879575a87e6f7d1b8633e7c6dc333dc96cd52798425069f58347  crates/quark-core/src/runtime/engine.rs
ff30b21c3e0b7dbc4fe4dedf9a2b931f65a85a33c62af90c02a53d2c25878009  crates/quark-core/src/features/pages/service.rs
2f3363600f695130300abdea1679eb29e624f3a2ef329982ece1702a5a13e0fb  crates/quark-core/src/runtime/cancel.rs
d02eeb27d7049e69179726966a8edc824d2ec0ce4cdf5f6b10da4b7a2aceaf17  crates/quark-core/src/features/pages/routes/tests.rs
```

`git diff --exit-code --` succeeds for `runtime/engine.rs`, `features/pages/service.rs` and `runtime/cancel.rs`. No production mutations remain. M2 was not rerun in this round; the cache-lock test and shared watchdog were left unchanged and passed the requested gate.

## Gate

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader
```

**PASS, exit 0.** Formatting and workspace/all-target Clippy with `-D warnings` passed. Exactly one matching test ran per filter: panic 0.05 s, cache locks 0.15 s, dropped request 1.66 s. Full gate log: `/tmp/spl25-fix1-gate.log`. `git diff --check` passed.

Actual gate tail:

```text
running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

   Doc-tests quark

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests quark_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


== GATE PASSED
```

Final changed-test SHA-256:

```text
d02eeb27d7049e69179726966a8edc824d2ec0ce4cdf5f6b10da4b7a2aceaf17  crates/quark-core/src/features/pages/routes/tests.rs
a5979b42b44a290e6c5cb2f9301b922608f4b76f577a13a520f91bcf2a55f967  crates/quark-core/tests/read_pool.rs
```

Only the two test files above and this report were authored in this round. Pre-existing test changes, shared fixtures, reports and coordinator bookkeeping were preserved. No full suite, cross-platform run, commit, push, issue change or additional agent was performed. The acknowledgement and timing evidence is local to this Mac; loaded CI and other operating systems remain unobserved.
