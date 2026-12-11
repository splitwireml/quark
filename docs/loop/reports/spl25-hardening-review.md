# SPL-25 test hardening review

Worker: `spl25-hardening-review`. Scope: the uncommitted test hardening and its shared watchdog. **Verdict: fix.** Two P2 findings; no P0 or P1 findings. The requested gate passed.

## Ranked findings

### R1 — P2 — Keep the follow-up on the engine that was poisoned

**Location:** `crates/quark-core/src/features/pages/routes/tests.rs:199-204` (fixture at lines 32-50).

The SQL follow-up takes a primary lock, but it is not guaranteed to be the poisoned primary. `app()` loads a CSV source with the columnar worker running. Opening its engine in the panic route queues an import (`runtime/engines.rs:107-110,147-149`). When that import finishes, `AppState::cache_ready` removes the source's engine from the catalog (`runtime/state.rs:129-166`). The next request can therefore open a fresh, unpoisoned engine.

**Failure scenario:** M1 is installed. The first request poisons engine A; the test/runtime thread is then descheduled while the tiny CSV import finishes and evicts A. The SQL request resumes, obtains engine B and returns three rows. Both assertions and the watchdog pass even though acquiring A's poisoned lock would wedge. M1+M1b has the same escape. Engine destruction does not reacquire primary (`runtime/engine.rs:164-169`), so dropping A does not force this schedule to fail.

**Fix:** Give this test a stable engine: stop the columnar worker before the first engine is opened, or use a DuckDB source fixture that does not enqueue imports. Keep the SQL follow-up and whole-action watchdog. Verify M1 and M1+M1b with a controlled delay between the two requests as well as the normal schedule. This is a source-traced interleaving, not a newly executed mutation reproduction.

### R2 — P2 — Observe reader acquisition before treating the pool as saturated

**Location:** `crates/quark-core/tests/read_pool.rs:160-170`.

Sending `reader_count()` sockets, sleeping 500 ms and seeing no quick response for 200 ms does not establish that all slow requests have acquired readers. `send_sql` only writes to TCP; `is_pending` only observes that no response byte arrived. Neither acknowledges server acceptance, blocking-task execution or lease acquisition.

**Failure scenario:** Under M3, N-1 slow requests have leases, while the last slow request and the quick request are still awaiting scheduling. The quick socket's 200 ms read expires, satisfying the alleged saturation check. The last slow socket is dropped; the quick handler then wins scheduling and uses the spare reader before that slow handler acquires it. It returns 200 within the deadline and all N-1 kept sockets remain pending. The test passes without any running query being interrupted or any occupied reader being freed. A loaded runner makes this ordering more plausible; TCP submission order does not impose handler or blocking-task execution order.

**Fix:** Add a bounded, test-owned acknowledgement that each of the N slow queries has acquired a reader/started executing before sending the quick request and dropping one socket. A fixture callback/table function can report query entry; keep the TCP cancellation and checks of every kept socket. Preserve a bounded response wait, with CI headroom, after establishing that precondition. The pending-response check can remain an additional assertion, but cannot substitute for the acknowledgement. This is a source-traced scheduling gap; no false pass was observed in the unmutated runs below.

## Gate and verification

Executed with rustup first on `PATH`, on this Mac:

```sh
docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader
```

**PASS, exit 0.** `cargo fmt --all --check` and workspace/all-target Clippy with `-D warnings` passed. Exactly one matching test ran for each filter:

| Test | Result | Libtest elapsed |
| --- | --- | --- |
| `panic_does_not_wedge_the_engine` | PASS | 0.18 s |
| `cache_locks_are_free_while_a_page_runs` | PASS | 0.05 s |
| `dropped_request_frees_only_its_reader` | PASS | 1.40 s |

The gate ended with `== GATE PASSED`. `git diff --check` passed.

For the one-second cancellation deadline concern, also launched four concurrent copies of the freshly gated `target/debug/deps/read_pool-8aa5954dc352cdfe` binary, each with `dropped_request_frees_only_its_reader --exact --nocapture`, under a Python process supervisor with a 25-second wait bound and kill/reap cleanup. All four exited 0, each reporting 1.43 s for the complete test. This did not reproduce a timing failure and does not establish Ubuntu/Windows or loaded-CI reliability. No separate timing-only finding is asserted.

Read the code worker's raw M1, M1+M1b, M2 and M3 logs and timing JSON in `/tmp/spl25-hardening-evidence/`. They record failure exit 101 before their external watchdog, consistent with the implementation report. These are prior-worker mutation runs, not independent reruns by this read-only reviewer.

## Other review conclusions

- The outer `finishes_within` worker contains the complete runtime lifetime for the panic test and the complete scoped-thread lifetime for the cache test. On timeout it detaches rather than joining. A wedged blocking task or scoped join therefore does not trap the libtest thread. Success joins normally and worker panics propagate.
- Under M1/M2, detached threads and their resources can survive until process exit. This is intentional failure-path containment, not successful cleanup; their test-local engines are not shared by other tests. The helper reuses `thread_finished` and is small enough for its two callers. No additional helper duplication or over-engineering finding.
- The integration server already uses five-second `shutdown_timeout`, bounding its wait for unfinished blocking tasks. It can abandon those tasks on failure; the four local successful runs do not prove all possible shutdown regressions are bounded.
- All four changed Rust files are tests or the `#[cfg(test)]` fixtures module (`runtime/state.rs:230-231`). No production code change remains. The three production-file SHA-256 values exactly match the restored values in the code worker's report. The `workers-log.md` diff is coordinator bookkeeping and was left alone.
- No full suite, new source mutation, cross-platform run, commit, issue change or other agent was performed. The only authored file is this report.

## Reviewed source snapshot

SHA-256 at review completion:

```text
9817837ae431bacbcf41fed8e8b4883f057b328401ea93414eb8ea0bf40b550d  crates/quark-core/src/features/pages/routes/tests.rs
8f935fecc64dd62926fa47cc1770ce7f03cd8e24850f3d70635b0b67151eb84d  crates/quark-core/src/features/pages/service/tests/results.rs
3a87b768c61d4a05c2df8996bfa858bcdc4b3329988ed8957b3d6851bece1e24  crates/quark-core/src/runtime/state/fixtures.rs
095b052ff2f6b3a237fed4a5aef21aa1e358cc505470489ac4701b4a158be416  crates/quark-core/tests/read_pool.rs
```
