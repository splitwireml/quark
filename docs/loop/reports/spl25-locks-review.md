# SPL-25 locks, step 4: review

Reviewed the uncommitted diff against `b3c520413d66566b35d4f513d0b5ac6fa25ee419` on `rust-desktop/macos-backlog`. Read the brief, worker rules, design sections 2 and 4, deviations 37/48, and the tests/code reports. `t1ct` explicitly extended read access to any necessary repository dependencies; only this report was edited. No agents, commits, pushes, or external service changes.

## Ranked findings

### R1 — P1: the new lock-test helper can hang after its timeout

**Location:** `crates/quark-core/src/runtime/state/fixtures.rs:150-163`, especially the unconditional `handle.join()` at lines 151 and 162 and `probe.join()` at line 163.

The channel waits are bounded, but the worker joins are not. If the action deadlocks before reaching the requested pause point, `paused.recv_timeout(WAIT)` expires and the error branch immediately joins that same blocked action. The promised panic at line 152 is never reached. If the action deadlocks after the pause is released, the normal path hangs at line 162 instead. A permanently blocked catalog probe similarly hangs at line 163. This contradicts the helper's claim that every wait is bounded and means a green run does not establish that these regression tests fail promptly on lock failures.

**Concrete failure scenario:** accidentally omit `drop(catalog)` at `runtime/sources.rs:55` while retaining the new revalidation at lines 58-62. In the queue-import test, registration attempts to acquire its own catalog mutex during revalidation before reaching the `queue_import` pause point. After 60 seconds, the helper blocks forever in its timeout-branch join. In the workspace-drop test, the hook is reached, the probe times out, and the action is released; the action then deadlocks in that same revalidation and the helper blocks forever in its normal-path join. These are control-flow findings from the reviewed source; I did not edit production code to inject the regression.

**Suggested fix:** bound completion of both the action and the probe as well as arrival at the pause point. Release/disconnect the pause on every failure path, and never unconditionally join a thread that has not finished. A small helper using completion channels or a deadline around `JoinHandle::is_finished()` can join finished threads and fail on stalled ones; use a subprocess watchdog if teardown must also be guaranteed despite a stuck thread. Add a watchdog check for an action that never reaches the pause point and one that stalls after release, and show that both end in failure within the bound. Keep the existing lock-availability assertions and their original RED controls.

No P0 or additional P1/P2 findings.

## Review of the production changes

- `register_source` publishes the source and removes the old engine under one catalog guard, then drops the removed `Arc`s outside it. A request holding an existing engine keeps its own `Arc`; closing the removed instance does not close a newly opened workspace. The engine-open path checks its source-id snapshot before publishing, covering ordinary additions/removals during an open.
- Full-record revalidation skips an obsolete registration after the old workspace closes. There is still a window between that check and enqueueing, but a late completion cannot insert a source. The callback's key and snapshot checks protect a replacement that uses a different file/cache key. The single columnar worker skips keys already ready or previously failed, so two queued requests for an unchanged key do not produce two successful imports while the first cache remains present.
- `source_path` validates and snapshots its path under the guard, then applies the same expansion function. A concurrent removal can leave this overlapping read returning the captured path, consistent with the successful lookup preceding that removal. No response-shape or ordinary error-path change was found.
- The new duplicate-id branch changes the internal policy to first publication wins. The current HTTP paths generate fresh ids, and workbook confirmation consumes its pending stage under the lock, so I found no normal HTTP route that submits two different source records with the same id. This is not equivalent to proving arbitrary direct callers receive the winning record: `register_source` still returns only `()`.
- The three new lock tests place their hooks inside the relevant slow operations. With the old lock scope those hooks would pause while holding the catalog, making the two-second probe fail. This agrees with the tester's recorded RED run; I did not rerun that mutation because the review is read-only.
- Hook storage, installation, and the `Engine` drop override are `#[cfg(test)]`. Non-test builds retain only empty `pause_point` calls, following the existing `before_open` pattern; they have no hook state or blocking behavior.
- The existing `uses_cache` orphan-cleanup scan still computes filesystem-based keys under the catalog lock. The existing deletion/re-registration persistence window also remains. These predate this patch and are not reported as newly introduced defects.

The lock-scope changes are small enough as written. The simpler correction for this review is to repair the test helper's completion bounds, without introducing a general production lock manager or moving the slow operations back under the guard.

## Independent validation

Executed with rustup first on `PATH`, in terminal `t1d6` / `spl25-locks-review-gate`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick catalog_is_free_while register_source source_path runtime::state::tests
```

Exit 0; final output `== GATE PASSED`.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `catalog_is_free_while` | 4 passed |
| `register_source` | 6 passed |
| `source_path` | 2 passed |
| `runtime::state::tests` | 9 passed |
| `git diff --check` | PASS |

Filters overlap; these counts are not a count of distinct tests. The new registration race tests stop the worker, and the late-completion test invokes the callback directly. Passing them establishes those exercised schedules, not exhaustive worker scheduling or platform behavior. No full gate, runtime mutation, Windows run, or UI validation was performed. CodeGraph reported that no usable index exists; ordinary source inspection was used without indexing.

Reviewed source SHA-256 values:

```text
ac1996544f9698fc06bf340b55c1c2c9097554c1c81459d8e7ef43a84fa3f137  crates/quark-core/src/runtime/sources.rs
25b4652882779dfe5c997ef59a71c92686c78772c163a9a332655db513ecc596  crates/quark-core/src/runtime/state.rs
d12cbe19cc3e594656da27a1385f30992cf1cfa1bd524e25e5fbe467825ac6ff  crates/quark-core/src/runtime/state/fixtures.rs
60a6788c2450879575a87e6f7d1b8633e7c6dc333dc96cd52798425069f58347  crates/quark-core/src/runtime/engine.rs
0d358239bd58ffe048550061ed7064e4f0ea33c6bd7eb037ef5ee819923b69bd  crates/quark-core/src/runtime/sources/tests.rs
00392f17456660cbc77375e448134593612615ce7e14f4030dfc9c39a3ce111e  crates/quark-core/src/runtime/state/tests.rs
d811dbfc8f58d3b36a77f5a13fda9a8daedf3a2b00ae770224cee85b1c35b91b  crates/quark-core/src/features/sources/attach.rs
685f6fbec36f6e13b1fa71ab9059df16175e49efd20362620764c4967e685cea  crates/quark-core/src/features/sources/attach/tests.rs
```

Verdict: `fix`.
