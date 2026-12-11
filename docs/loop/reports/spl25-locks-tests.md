# SPL-25 locks, step 1: failing tests (spl25-locks-tests)

## Tests

| Test | File:line | Debt |
|---|---|---|
| `catalog_is_free_while_register_source_drops_the_workspace_engine` | `crates/quark-core/src/runtime/sources/tests.rs:113` | #37 (old workspace engine dropped under the lock) |
| `catalog_is_free_while_register_source_queues_the_import` | `crates/quark-core/src/runtime/sources/tests.rs:135` | #37 (`queue_import` under the lock) |
| `catalog_is_free_while_source_path_resolves_the_path` | `crates/quark-core/src/features/sources/attach/tests.rs:37` | #48 (`canonicalize` under the lock) |

Each test runs the action on its own thread, stalls it at a pause point inside the slow step,
then locks the catalog from a third thread. If that lock takes longer than 2 s (`LOCK_PROBE`),
the test fails. Every wait is bounded (2 s probe, 60 s `WAIT` for reaching the step), so a held
lock fails the test and never hangs it. An action that never reaches its step panics with
"the action never reached `<step>`", so moving the slow step to another thread or deleting the
pause point is visible, not a silent pass.

The #37 tests go through `attach_database` (a real `.duckdb` file attached to project `p`), which
calls `register_source`. The drop test first opens and caches `project_p`'s workspace engine.

## Failure output on the current code (trimmed)

```
test features::sources::attach::tests::catalog_is_free_while_source_path_resolves_the_path ... FAILED
test runtime::sources::tests::catalog_is_free_while_register_source_queues_the_import ... FAILED
test runtime::sources::tests::catalog_is_free_while_register_source_drops_the_workspace_engine ... FAILED

panicked at crates/quark-core/src/features/sources/attach/tests.rs:59:5:
the catalog stayed locked while source_path canonicalized the path
panicked at crates/quark-core/src/runtime/sources/tests.rs:144:5:
the catalog stayed locked while register_source queued the import
panicked at crates/quark-core/src/runtime/sources/tests.rs:125:5:
the catalog stayed locked while register_source dropped the old workspace engine

test result: FAILED. 1 passed; 3 failed; ... finished in 2.06s
```

All three fail on the lock assertion. They do not fail by panicking or by timing out.

**Right-reason check:** I applied a quick fix as a temporary experiment: in `register_source`,
keep the removed engine, push the source, release the guard, then drop the engine and call
`queue_import`; in `source_path`, clone the source and drop the guard before `expand_path`.
All three tests passed in 0.06 s. I then restored the original files, so the code is still
unfixed. The existing `catalog_is_free_while_an_engine_opens` passes in both runs.

## Seam added (all `#[cfg(test)]`, no behaviour change in builds)

- `runtime/state.rs:183-214`: a thread-local `PAUSE_HOOK` plus `pause_point(step)` and
  `set_pause_hook(hook)`, the same pattern as `engines.rs`'s `set_before_open`. `pause_point` is
  an empty fn outside tests and uses `try_with`, because engines also drop while thread-locals
  are torn down.
- Pause points: `pause_point("queue_import")` is the first line of `AppState::queue_import`
  (`state.rs:108`); `pause_point("canonicalize")` comes right before the `canonicalize` walk in
  `expand_with_home` (`attach.rs:97`).
- `runtime/engine.rs:162-170`: `#[cfg(test)] impl Drop for Engine` calls
  `pause_point("workspace_engine_drop")` for workspace engines only. Nothing destructures
  `Engine`, so the impl compiles everywhere.
- `runtime/state/fixtures.rs:126+`: the shared helper `catalog_free_during(state, step, action) -> (bool, T)`
  and `LOCK_PROBE`.

**Note for the code worker:** the pause points sit inside the slow operations
(`queue_import`, the engine's drop, the canonicalize walk), not at `register_source`'s or
`source_path`'s call sites. Move the calls out of the lock and leave the pause points where they
are.

## Gate list

```
docs/loop/gate.sh quick catalog_is_free_while
```

The filter matches the 3 new tests plus the existing `catalog_is_free_while_an_engine_opens`.
fmt and clippy pass with the seam in place; the quick gate is red only on the 3 new tests.
