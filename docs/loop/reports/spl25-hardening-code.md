# SPL-25 test hardening, step 2: code

Worker: `spl25-hardening-code`. Scope: test code only; no production changes remain.

## Changes

- `runtime/state/fixtures.rs`: shared `finishes_within` reuses the existing `thread_finished` deadline polling. It joins only finished workers, forwards their original panic, and detaches an unfinished worker when the deadline assertion fails. Both hardened unit tests use it with a 10-second bound.
- `pages/routes/tests.rs`: the panic test now follows the panic with `/api/nodes/legacy/sql`, `SELECT a FROM data`, so `run_page` must lock the poisoned primary. The entire app, manually built Tokio runtime, request sequence and runtime destruction live inside the bounded worker. Thus even stuck `spawn_blocking` work or runtime teardown cannot trap the libtest thread.
- `pages/service/tests/results.rs`: the whole existing cache-lock test runs inside that watchdog. This bounds engine setup, lock probes, pause handling, the scoped page join, assertions and destruction. All three original lock probes, the two-scan check and resume assertions remain. Inner threads may remain stuck under a mutation; the outer test fails instead of joining them indefinitely.
- `tests/read_pool.rs`: fills `reader_count()` readers (4 here: this Mac reports 10 CPUs), first confirms that a quick page is pending with the full pool, drops exactly one slow connection, and requires that already queued page to answer within one second. Every other slow connection must still be pending. Extracted `Server::read_answer` retains the existing HTTP parsing for both this socket and `answer_of`. The existing server destructor bounds runtime shutdown at five seconds even on assertion failure.

## Mutation proof

Applied exactly M1, M1+M1b, M2 and M3 from `spl25-hardening-tests.md`, one case at a time. Each case rebuilt only the relevant test target using rustup Cargo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo test -p quark-core --locked --lib --no-run --message-format=json
# M3 instead uses --test read_pool in place of --lib.
<executable from compiler-artifact JSON> <test filter> --nocapture
```

A Python `Popen` launched the **prebuilt test executable itself**, with output to a regular file; `wait(timeout=20)` would kill and reap that exact executable. It did not wrap Cargo or depend on a pipe closing. All four exited with libtest failure code 101 before that external watchdog, as required.

| Mutation | Hardened test | Exit | Process wall time | External watchdog fired |
| --- | --- | --- | --- | --- |
| M1 | `panic_does_not_wedge_the_engine` | 101 | 11.040 s | no |
| M1+M1b | `panic_does_not_wedge_the_engine` | 101 | 11.012 s | no |
| M2 | `cache_locks_are_free_while_a_page_runs` | 101 | 11.044 s | no |
| M3 | `dropped_request_frees_only_its_reader` | 101 | 7.693 s | no |

M1, M1+M1b and M2 each report `finished in 10.00s` and:

```text
the test action did not finish within 10s
test result: FAILED. 0 passed; 1 failed
```

M3 reports `finished in 6.75s` (one-second socket read timeout, setup/pending checks and the bounded five-second runtime shutdown). It fails reading the quick response:

```text
called `Result::unwrap()` on an `Err` value: Os { code: 35, kind: WouldBlock, message: "Resource temporarily unavailable" }
test result: FAILED. 0 passed; 1 failed
```

The runner restores its original production byte snapshots in `finally`, and verifies byte equality. Final SHA-256:

- `crates/quark-core/src/runtime/engine.rs`: `60a6788c2450879575a87e6f7d1b8633e7c6dc333dc96cd52798425069f58347`
- `crates/quark-core/src/features/pages/service.rs`: `ff30b21c3e0b7dbc4fe4dedf9a2b931f65a85a33c62af90c02a53d2c25878009`
- `crates/quark-core/src/runtime/cancel.rs`: `2f3363600f695130300abdea1679eb29e624f3a2ef329982ece1702a5a13e0fb`

`git diff --exit-code --` over those three production files succeeds. Raw run logs, per-case production mutation diffs, Cargo build output and timing JSON remain in `/tmp/spl25-hardening-evidence/`; the reproducer is `/tmp/spl25-hardening-mutations.py`.

## Gate

Command:

```sh
docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader
```

**PASS**, exit 0. `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` passed. Hardened tests after reverting all mutations: panic 0.04 s, cache locks 0.15 s, dropped request 1.34 s; each ran once and passed.

Actual gate tail:

```text

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

   Doc-tests quark

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests quark_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


== GATE PASSED
```

Additional neighboring checks passed after the gate:

```text
runtime::engine::tests::poisoned_engine_lock_recovers ... ok (0.02 s)
page_is_served_while_a_slow_query_runs ... ok (2.24 s)
burst_of_requests_with_drops_never_deadlocks ... ok (0.45 s)
```

`git diff --check` also passed. Parent-owned `docs/loop/workers-log.md` and pre-existing untracked brief/red-evidence files were preserved.

## Limits

Only the requested quick gate and scoped neighboring tests are in scope; the full suite, Python/backend parity and frontend runtime were not run. Detached threads are deliberately abandoned only when a regression already fails the test; successful runs join normally. No commits, pushes, external issue changes or additional agents.
