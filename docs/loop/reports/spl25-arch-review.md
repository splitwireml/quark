# SPL-25 architecture fix review

What this change does: replaces feature-level database attachment in the two runtime lock tests with direct runtime source registration. It reuses the existing CSV, project and state fixtures.

## Findings

No P0, P1 or P2 findings. **Verdict: ship.**

## Coverage and architecture

- `crates/quark-core/src/runtime/sources/tests.rs:116-132`: the drop test still opens and caches a real project workspace, releases the caller's engine reference, registers another source, probes the catalog at `workspace_engine_drop`, and verifies that the old workspace was removed. The new source engine is a node, so its destructor cannot satisfy the workspace pause point accidentally.
- `crates/quark-core/src/runtime/sources/tests.rs:138-151`: the queue test still probes the actual `queue_import` call and verifies that the project has two sources afterward. The new CSV fixture has a real import job, unlike the old database fixture, for which `import_job` returns `None`. The shared fixture stops the worker to prevent completion races; `queue_import` still reaches cache-key work and the columnar mutex (`runtime/state.rs:107-123`). This tests lock placement, not successful background import execution.
- Both tests retain `catalog_free_during` from `runtime/state/fixtures.rs:163`: it requires arrival at the named pause point, holds the action there while another thread attempts the catalog lock, and bounds the waits. Returning the slow operation under the catalog lock therefore makes the probe fail; skipping the operation cannot silently pass.
- `docs/loop/reports/spl25-arch-fix.md` records the implementer's negative control: both tests failed at their intended lock assertions, exit 101, with drop and queue moved under the catalog guard. I inspected the current production ordering and probe implementation; I did not repeat source mutations in this read-only review.
- The architecture test and gate have no uncommitted changes. The runtime tests import runtime fixtures and registry types directly; there is no feature import hidden behind a replacement helper or exemption. `shell_layers_cannot_reach_features` still scans runtime test files.
- `project_and_source` and `register` replace the two previous local helpers. They delegate to existing runtime builders, engine opening and registration; no new fixture machinery or duplicate lock probe was added. The existing `paused_registration` serves different race-test synchronization and result tracking.

## Gate

Independently ran with rustup first on PATH:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick catalog_is_free_while register_source
```

**PASS**, exit 0:

- `cargo fmt --all --check`: passed.
- Workspace all-target clippy with `-D warnings`: passed.
- Architecture target: 11 passed, 0 failed, 0 filtered.
- `catalog_is_free_while`: 4 passed, including both registration probes.
- `register_source`: 6 passed, including both registration probes and the deletion/replacement race tests.
- Final output: `== GATE PASSED`.

Reviewed HEAD `20a1c0ac981b7645b4dc49a155c11ce4275816ff` plus the uncommitted test diff. SHA-256 of the reviewed `runtime/sources/tests.rs`: `72a373a77100957a85c1a403dda3f6606a11f282279b3e130363003addb1405c`.

Not checked: full suite and a fresh mutation run, neither required by this read-only brief. CodeGraph was attempted first but reported no usable index, so source inspection used normal read-only tools. Only this report was written.
