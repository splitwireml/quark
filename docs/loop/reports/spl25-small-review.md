# SPL-25 #52 / #45 review

What this change does: Moves frontend preparation and workspace all-target Clippy into the three-OS `core` matrix, leaving `lint` as a format-only job. Restricts HTTP request helpers to the core library crate.

Verdict: **ship** (the scoped diff). No P0, P1 or P2 findings in the reviewed changes. The existing architecture failure below is separate and remains unresolved.

## Workflow checks

- **Windows — `.github/workflows/ci.yml:32`:** `npm ci && npm run build` is valid in the default `pwsh` shell. PowerShell 7 supports `&&`, skips the build after an install failure, and GitHub's shell wrapper propagates the native command exit status. This is not the older Windows PowerShell 5.1 shell. Sources: [GitHub shell behavior](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#jobsjob_idstepsshell), [Microsoft chain operators](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_pipeline_chain_operators?view=powershell-7.5).
- **Ubuntu — lines 22–26:** The folded YAML produces one `apt-get update && apt-get install` command. Its packages match [Tauri's Debian/Ubuntu prerequisites](https://v2.tauri.app/start/prerequisites/#linux). The Linux condition avoids running apt on macOS and Windows. Xvfb is unnecessary for Clippy and the retained core tests; this job does not launch the desktop window.
- **macOS:** Frontend preparation precedes workspace Clippy, including the desktop crate. The requested local gate checked this host successfully. No new platform-specific shell expressions are introduced on this leg.
- **Caching — lines 27–37:** The npm lockfile path is relative to the repository root, while installation/build runs in `frontend`, as required. `setup-node` caches downloaded packages, not `node_modules`, so `npm ci` remains necessary. Rust's existing OS-specific shared keys and save restrictions are retained; the workspace target directory remains the default cache location. No cross-OS Rust cache sharing was introduced. Sources: [setup-node v4 cache examples](https://raw.githubusercontent.com/actions/setup-node/v4/docs/advanced-usage.md), [rust-cache v2 inputs and key details](https://raw.githubusercontent.com/Swatinem/rust-cache/v2/README.md).
- **Coverage / `lint` — lines 38–53:** No previous lint check is lost: formatting remains, and workspace Clippy gains `--all-targets` on all three platforms. The frontend job still runs its tests, type check and build. Retaining `lint` is reasonable as an independent early format check that does not wait for npm, native packages or compilation. The matrix format steps duplicate it; consolidating formatting is optional, not a correctness fix.

## Visibility checks

- Searches of `src-tauri`, `crates/quark-core/src/bin`, `crates/quark-core/tests` and root `tests` found no caller of the narrowed helpers or module, including grouped imports/re-exports. Workspace all-target Clippy also compiled the desktop crate, binaries and integration test targets without visibility errors on macOS.
- `blocking`, `ApiJson` and its field, `Reader` and its methods remain accessible to feature routes inside the core crate. `Project`, `EngineFor` and their fields no longer form an external API. Trait implementations retain their required associated items, including the `Format` extractor implementation.
- Every remaining unrestricted public HTTP API has an external use: the router serves the desktop, development server and integration tests; `secure` and every public security helper/config field are used by `src-tauri/src/lib.rs:5–8,57–69,145`.
- `Project` and `EngineFor` could be module-private because their present callers are within `deps` and its tests. Their `pub(crate)` visibility meets #45's requested ceiling and does not expose them outside the library. The non-test-only dead-code expectation preserves the existing test-only `Project` extractor; it does not change request behavior.

## Validation

1. `export PATH="$HOME/.cargo/bin:$PATH"; docs/loop/gate.sh quick architecture` — **PASS, exit 0**. Formatting and `cargo clippy --workspace --all-targets --locked -- -D warnings` passed.
2. **Gate limitation:** the script passes `architecture` as a test-name filter, not `--test architecture`. It ran **zero tests**; the architecture binary reported `0 passed; 11 filtered out`. The earlier implementation report's claim that architecture tests passed is therefore unsupported by that command.
3. Supplemental `export PATH="$HOME/.cargo/bin:$PATH"; cargo test -p quark-core --test architecture --locked` — **FAIL, exit 101: 10 passed, 1 failed**:

   ```text
   shell_layers_cannot_reach_features ... FAILED
   runtime/sources/tests.rs: imports crate::features, which runtime/ must not reach
   runtime/sources/tests.rs: imports crate::features, which runtime/ must not reach
   ```

   This failure predates the scoped diff: both `crates/quark-core/tests/architecture.rs` and `crates/quark-core/src/runtime/sources/tests.rs` are byte-for-byte identical to `HEAD` (`0b7ea966e7383282e6c9f10f3fc33c0517b3e86d`). No source or test fixes were made. Follow-up: run the architecture target explicitly in the gate and resolve the existing test dependency violation; the current name filter can falsely report a green architecture check.
4. Independent Ruby YAML parse — **PASS**. `git diff --check` for the three reviewed files — **PASS**.

Not checked: actual Windows/Ubuntu runner execution, remote cache hits, desktop runtime or the full test suite. CodeGraph was attempted first but reported no usable index. Only this report was written.
