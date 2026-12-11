# SPL-25 locks, step 2: code (spl25-locks-code)

Status: PASS. Required quick gate passed. No commit or push.

## Changes

- `crates/quark-core/src/runtime/sources.rs`, `AppState::register_source`: save the registry and publish the source under the catalog lock, retain removed workspace/default-source engines, then release the lock before dropping them. Check that the complete source record is still current before calling `queue_import` outside the lock. A registration whose id is already active keeps the first publication, matching the existing-engine winner in L3's open path; it adds no duplicate source or registry entry and does not replace its engine.
- `crates/quark-core/src/features/sources/attach.rs`, `source_path`: validate the project and source and clone only its `PathBuf` under the catalog lock; perform expansion/canonicalization after releasing the guard. Response shape, path expansion and errors are unchanged.
- `crates/quark-core/src/runtime/state.rs`, `AppState::cache_ready`: approved scope extension from `t1ct` via hc. Snapshot the current source, compute its import key outside the catalog lock, then verify the complete snapshot is still current under the lock. Only a completion with the matching key can evict that source's current engines. A stale completion follows the existing orphan-cache cleanup rule and preserves a cache shared by another source. The pre-existing `uses_cache` cleanup check remains unchanged.
- Added tests only in `runtime/sources/tests.rs` and `runtime/state/tests.rs`. Existing tests and the pause-point seam were preserved.

## Races considered

| Interleaving | Handling and evidence |
|---|---|
| Delete while the old workspace closes | The source was already published, so deletion can find it. After the close, full-record revalidation skips its import. `register_source_skips_import_if_deleted_while_workspace_drops` pauses the actual close and deletes from the other thread. |
| Delete and register a replacement with the same id while the workspace closes | Revalidation compares the full record, so the superseded registration does not import the replacement's predecessor. `register_source_skips_import_if_replaced_while_workspace_drops` covers this. |
| A second registration for the same active id while the first queues | The first catalog publication wins under the lock. The losing engine drops after the catalog guard and no second registry/source entry is added. `register_source_with_same_id_keeps_the_first_publication` pauses the first registration inside `queue_import`, attempts a different source with that id, and checks the engine identity and both registry representations. |
| Delete after revalidation, while the import is queued/running | The completion callback cannot resurrect a source. Existing `ready_cache_for_deleted_source_is_removed` and `ready_cache_for_deleted_source_stays_while_another_source_uses_it` verify cleanup and shared-cache preservation. |
| Reuse a deleted id before the old import completes | Completion requires the current source's cache key and a still-current full source snapshot. The replacement engine stays installed, its remount flag stays clear, and the obsolete unshared cache is removed. `register_source_replacement_ignores_the_old_import_completion` simulates the late completion after a real delete and registration. |
| Catalog changes while the completion computes a cache key | The source snapshot is compared again under the catalog lock before evicting engines, following L3's snapshot/open/revalidate pattern. |
| Import finishes immediately | The source is published before the import is queued, so the callback can find it. The real-worker `views_switch_to_cache_with_identical_rows` success path passes. |
| Source removed while `source_path` resolves | This read returns the path captured when the source lookup succeeded. Resolution already tolerates missing files; it publishes no catalog state. |

## Validation

Required command (exit 0):

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick catalog_is_free_while register_source source_path
```

- `cargo fmt --all --check`: PASS.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: PASS, clean.
- `catalog_is_free_while`: 4 passed (the three assigned tests and L3's existing open test).
- `register_source`: 6 passed (two existing lock tests and four added race tests).
- `source_path`: 2 passed.
- First gate attempt caught one test assertion's unnecessary clone; corrected before the passing gate.
- `git diff --check`: PASS.

Negative control: temporarily bypassed only the completion's key equality check, ran `register_source_replacement_ignores_the_old_import_completion`, and observed FAIL because the replacement workspace engine had been removed. Restored the check before the passing gate. Log: `/tmp/spl25-locks-code-negative.log`.

Additional focused checks: `cargo test -p quark-core --locked runtime::state::tests` (9 passed), plus `cargo test -p quark-core --locked views_switch_to_cache_with_identical_rows` (1 passed). Log: `/tmp/spl25-locks-code-callback.log`.

Required gate output tail (`/tmp/spl25-locks-code-gate.log`):

```text
   Doc-tests quark

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests quark_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


== GATE PASSED
```

Full gate and platform UI checks were not run; this brief requests the focused quick gate. Registry disk persistence and the pre-existing orphan-cache cleanup behavior remain outside the lock-shortening changes.
