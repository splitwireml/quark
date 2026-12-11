# SPL-25 test hardening: recheck round 1

Worker: `spl25-hardening-recheck1`. Reviewed the full uncommitted diff on `rust-desktop/macos-backlog`, HEAD `38ad1a4f745fd6da82f81a9057a5ada5b2a8f3b8`, after reading the original review and fix report.

**R1: fixed. R2: fixed. Gate: PASS. Verdict: ship.** No new P0, P1 or P2 findings.

## R1 — fixed: follow-up retains the poisoned engine

`crates/quark-core/src/features/pages/routes/tests.rs:46-48` shuts down the fixture's state immediately after loading it, before any engine opens. `AppState::load` creates an empty engine catalog; `shutdown` takes the columnar worker out of that state and waits for it to stop (`runtime/state.rs:93-99,178-195`). Later `queue_import` cannot enqueue work because that state's worker is `None` (`runtime/state.rs:116-123`). The import-completion eviction that allowed the original false pass is therefore unavailable.

The panic and SQL follow-up still use the same router and node (`routes/tests.rs:203-214`). SQL classification takes primary (`features/pages/service.rs:71-80`), and the ten-second watchdog still encloses setup, requests and runtime teardown. No temporary delay remains in the reviewed source.

The shutdown is local to each newly created `AppState`; it changes no global switch or other fixture. It intentionally applies to the four tests using this module's private `app()` helper. All four passed together under the normal parallel libtest runner. The fix report records M1 and M1+M1b failures with both ordinary and delayed follow-ups, plus a passing delayed baseline. Those mutation results are prior-worker evidence, not independently rerun mutations in this read-only recheck.

## R2 — fixed: acknowledge occupied readers before cancellation

`crates/quark-core/tests/read_pool.rs:43-53` writes an acknowledgement from `ReaderEntered::func`; neither binding nor submitting the TCP request writes it. The route work runs inside `Reader::run` (`http/deps.rs:123-140`), and `Engine::read` acquires the reader and registers its cancellation ticket before invoking that work (`runtime/cancel.rs:71-87`). The lease spans the whole page operation, including its separate SQL statements.

The test submits exactly `reader_count()` distinct slow queries, waits for every corresponding acknowledgement, and verifies every slow socket remains pending before submitting the quick request (`read_pool.rs:209-234`). It then checks the quick request is pending, drops exactly one acknowledged slow request, requires a successful quick response, and checks every retained slow socket again (`read_pool.rs:235-255`). This removes the original acceptance/scheduling gap. The fix report's M3 timeout is consistent with this trace; M3 was not rerun here.

## Fix-introduced risks checked

- **Acknowledgement isolation and cleanup:** each invocation owns a fresh `tempfile::TempDir`, database, server and per-reader filenames. No shared acknowledgement channel, registry or filename exists across tests/processes. `fs::write` closes its file within the callback. The socket locals drop before `Server`, and the server drops before the temp directory; the retained `AppState` is released after runtime shutdown. Four concurrent copies of the actual integration test all passed. As before, a failure that outlasts the server's five-second shutdown timeout can abandon blocking work until process exit; this is bounded failure containment, not a guarantee of complete failure-path cleanup.
- **Windows paths:** filenames use `Path::join` under the platform temp directory; SQL literals double apostrophes, and paths are passed as SQL data without shell interpolation. No new hardcoded Unix root or separator assumption was found. The fixture uses `to_string_lossy`, as its existing source-path setup already does; arbitrary non-Unicode paths are not established by this review. Windows execution and Windows file-lock cleanup remain unobserved.
- **Timing:** reader entry has a ten-second deadline instead of the former 500 ms scheduling guess. The quick response has a five-second socket read timeout and elapsed-time assertion instead of the former one-second assertion. The 200 ms pending checks remain additional observations, not the sole evidence of reader acquisition. The two whole-action watchdogs retain ten seconds. Local concurrent runs found no timing failure; they do not establish reliability on loaded CI runners.
- **Remaining diff:** the cache-lock test and shared watchdog match the original review's hashes. The watchdog still bounds scoped joins/runtime teardown without joining an unfinished worker. All four changed Rust files are tests or the `#[cfg(test)]` fixtures module. The three production mutation targets remain byte-for-byte restored and have no git diff. Coordinator bookkeeping was left untouched.

## Verification

Executed with rustup first on `PATH`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick panic_does_not_wedge_the_engine cache_locks_are_free_while_a_page_runs dropped_request_frees_only_its_reader
```

**PASS, exit 0, ending `== GATE PASSED`.** Formatting and workspace/all-target Clippy with `-D warnings` passed. Exactly one matching test ran per filter:

| Test | Result | Libtest elapsed |
| --- | --- | --- |
| `panic_does_not_wedge_the_engine` | PASS | 0.16 s |
| `cache_locks_are_free_while_a_page_runs` | PASS | 0.04 s |
| `dropped_request_frees_only_its_reader` | PASS | 1.74 s |

Additional focused checks:

- `cargo test -p quark-core --locked --lib features::pages::routes::tests`: exit 0; all four route tests passed together in 0.07 s.
- Four simultaneous invocations of the gated `target/debug/deps/read_pool-8aa5954dc352cdfe` binary with `dropped_request_frees_only_its_reader --exact --nocapture`: all exited 0. Process wall times were 1.665, 1.690, 1.658 and 1.687 s; libtest times were 1.65, 1.67, 1.64 and 1.68 s. Each subprocess had a 30-second kill-and-reap timeout; none fired.
- `git diff --check`: PASS. `git diff --exit-code --` for `runtime/engine.rs`, `features/pages/service.rs` and `runtime/cancel.rs`: PASS.

No full suite, cross-platform run, source mutation, commit, push, issue change or additional agent was performed. Only this report was authored; test/build artifacts are the normal outputs of the requested and focused checks.

## Reviewed snapshot

These SHA-256 values were unchanged between review entry and completion:

```text
d02eeb27d7049e69179726966a8edc824d2ec0ce4cdf5f6b10da4b7a2aceaf17  crates/quark-core/src/features/pages/routes/tests.rs
8f935fecc64dd62926fa47cc1770ce7f03cd8e24850f3d70635b0b67151eb84d  crates/quark-core/src/features/pages/service/tests/results.rs
3a87b768c61d4a05c2df8996bfa858bcdc4b3329988ed8957b3d6851bece1e24  crates/quark-core/src/runtime/state/fixtures.rs
a5979b42b44a290e6c5cb2f9301b922608f4b76f577a13a520f91bcf2a55f967  crates/quark-core/tests/read_pool.rs
60a6788c2450879575a87e6f7d1b8633e7c6dc333dc96cd52798425069f58347  crates/quark-core/src/runtime/engine.rs
ff30b21c3e0b7dbc4fe4dedf9a2b931f65a85a33c62af90c02a53d2c25878009  crates/quark-core/src/features/pages/service.rs
2f3363600f695130300abdea1679eb29e624f3a2ef329982ece1702a5a13e0fb  crates/quark-core/src/runtime/cancel.rs
```
