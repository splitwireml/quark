# SPL-25 locks, step 5: fix round 1

Status: **PASS** for R1 and the requested quick gate. Only `crates/quark-core/src/runtime/state/fixtures.rs` and this report were edited by this worker. Existing production code, tests, lock assertions, and their panic messages are unchanged.

## Change

- Added `CATALOG_WAIT = 60s`, independent of the existing general `WAIT` and two-second `LOCK_PROBE`.
- Pause arrival uses `CATALOG_WAIT`. On arrival failure, disconnect the release channel first, then join the action only if `is_finished()` is already true. Otherwise detach it when its handle drops and retain the original panic: ``the action never reached `{step}` (it finished: {finished})``.
- After the lock probe, disconnect the release channel to resume the action. Both thread completions share one deadline of `CATALOG_WAIT` after release, polling `JoinHandle::is_finished()` at 1ms intervals. Join only after completion; a stalled action or probe panics and its unfinished handle drops without joining.
- The release sender also drops automatically on unwinding, including a probe-spawn failure. The pause receiver itself remains bounded. No unconditional join remains on an unfinished thread.

The bound applies per phase: up to 60s for arrival, 2s for the lock-availability observation, then a shared 60s completion deadline, plus scheduling overhead. Healthy tests do not sleep for the bound. A stuck thread is intentionally detached on failure and may retain its owned resources until the test process exits.

## Temporary mutation proof

Both controls changed only the fixture. Each temporarily reduced `CATALOG_WAIT` to 250ms, rebuilt the core unit-test binary, and ran:

```sh
target/debug/deps/quark_core-6f9d97c6d2f82b17 features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path --exact --nocapture
```

Each process had an independent five-second Python subprocess watchdog. Neither watchdog fired. Test-harness timing excludes process startup; wall timing includes it. Compilation is outside both timings.

| Mutation | Build | Harness test duration | Process wall time | Test exit |
| --- | --- | --- | --- | --- |
| (a) Action never reaches pause | 4.54s | 0.28s | 1.254s | 101, expected failure |
| (b) Action stalls after release | 1.82s | 0.27s | 1.237s | 101, expected failure |

### (a) Never reaches the pause

Installed the hook, then parked indefinitely before calling the action for `canonicalize`:

```rust
if step == "canonicalize" {
    loop { thread::park(); }
}
action()
```

Captured output:

```text
running 1 test
test features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path ... FAILED

failures:

failures:
    features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 460 filtered out; finished in 0.28s


thread 'features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path' (41555768) panicked at crates/quark-core/src/runtime/state/fixtures.rs:169:9:
the action never reached `canonicalize` (it finished: false)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

EXIT 101; test process wall time 1.254s; watchdog 5s (not triggered)
```

### (b) Stalls after release

Ran the action through its real pause and release, then parked indefinitely before the action thread could return:

```rust
let value = action();
if step == "canonicalize" {
    loop { thread::park(); }
}
value
```

Captured output:

```text
running 1 test
test features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path ... FAILED

failures:

failures:
    features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 460 filtered out; finished in 0.27s


thread 'features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path' (41556325) panicked at crates/quark-core/src/runtime/state/fixtures.rs:182:5:
timed out waiting for the action at `canonicalize` to finish
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

EXIT 101; test process wall time 1.237s; watchdog 5s (not triggered)
```

The runner restored the entire fixture in `finally` after each mutation and verified both restorations had SHA-256 `3d895fbcdc06224d870f0957bf4e7db213e2d47e642399546e410e1e3bef6262`. The final gate rebuilt the restored 60-second candidate. All seven other source/test hashes listed by the review still match that review.

## Required gate

Executed in `t1dc` / `spl25-fix1-gate` with rustup first on PATH:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick catalog_is_free_while register_source source_path runtime::state::tests
```

Exit 0. `cargo fmt --all --check` and workspace/all-target Clippy with `-D warnings` passed. Filters passed: `catalog_is_free_while` 4 tests; `register_source` 6; `source_path` 2; `runtime::state::tests` 9. Filters overlap. `git diff --check` also passed.

Gate tail:

```text
   Doc-tests quark

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests quark_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


== GATE PASSED
```

Raw local logs: `/tmp/spl25-locks-fix1-mutation-a.log`, `/tmp/spl25-locks-fix1-mutation-b.log`, `/tmp/spl25-locks-fix1-gate.log`. The mutation runner is `/tmp/spl25-locks-fix1-mutation.py`.

No full gate or platform/UI validation was requested or run. The probe completion bound was inspected in code; the two requested mutation runs exercise arrival and action completion. No production code, commits, remotes, Linear, or credentials were touched. No additional agents were started.
