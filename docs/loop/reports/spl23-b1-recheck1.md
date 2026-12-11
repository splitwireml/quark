# SPL-23 batch 1: recheck round 1

Worker: `spl23-b1-recheck1`. Branch: `rust-desktop/macos-backlog`. Verdict: **fix**.

Read-only review apart from this report. Reviewed the original review, fix report, binding ledger L35, full tracked uncommitted diff, and the new batch files. No real build was rerun, as instructed. The fix worker's build log was read at `/tmp/spl23-b1-fix1-build.log`.

## Original findings

| Finding | Status | Evidence |
| --- | --- | --- |
| 1. Bundle working directory | **fixed** | `.github/workflows/ci.yml:107` invokes the installed CLI through Node from the repository root. The preceding frontend directory override is step-local. The existing build log shows frontend compilation, Rust compilation, and `Built application at: .../target/debug/quark`. This is the fix worker's executed build evidence, not an independently repeated build. |
| 2. Action-check bypasses | **open** | The three original routes are fixed: flow mappings and local actions reject explicitly, and `.yaml` joins `.yml` discovery. However, other valid YAML spellings of an executable `uses` key still bypass the checker; see R1. L35 permits rejecting unsupported forms, but these forms are silently accepted. |
| 3. Digest-pinned Docker false positive | **fixed** | The actual checker accepts `docker://alpine@sha256:` followed by 64 hex characters and rejects `docker://alpine:latest`. The committed-in-progress controls also reject a truncated digest. This checks syntax, not digest availability. |

## Ranked findings

### R1. P2 — Valid alternative YAML key syntax still bypasses the action guard

**Location:** `tests/test_ci_supply_chain.py:25`, `:50`.

The initial `USES_KEY.search` decides whether a line is inspected at all. Both of these steps decode to the ordinary mapping `{"uses":"actions/checkout@v4"}`, but neither contains the literal key pattern the regex requires:

```yaml
- "us\u0065s": actions/checkout@v4
```

```yaml
- ? uses
  : actions/checkout@v4
```

Independent in-memory probes appended a separate valid job to the current workflow, patched only the checker's `read` function, and invoked `test_every_action_is_pinned_to_a_full_sha`. Both workflows were **ACCEPTED**. Ruby `YAML.safe_load` independently parsed each complete workflow and returned `[{"uses":"actions/checkout@v4"}]` for the added job's steps. No repository probe files were written and no workflow was dispatched.

This leaves mutable action references undetected despite the claimed fail-closed behavior. The original flow-style and local-action probes now reject correctly; those changes do not close this route.

**Fix:** inspect decoded workflow mapping keys with a YAML parser, or explicitly reject unsupported quoted/escaped and explicit-key syntax before the skip path. Keep local actions rejected under L35. Add negative controls for both demonstrated forms.

### R2. P2 — The broader scan mistakes shell-script contents for action references

**Location:** `tests/test_ci_supply_chain.py:49-56`.

The new unanchored key search also scans block-scalar contents. This valid job step contains no action reference:

```yaml
- run: |
    echo "uses: actions/checkout@v4"
```

Appended as a separate job to the current pinned workflow, it is **REJECTED** by the actual checker at the `echo` line. Ruby's YAML parser confirms the step has only a `run` key. Documentation, diagnostics, and workflow-generation commands can therefore fail the supply-chain gate for ordinary script text. The old anchored matcher did not interpret that line as an action, so this is a regression in the fix.

**Fix:** inspect actual YAML `uses` mapping keys, excluding scalar contents. If retaining a deliberately restricted text grammar, track scalar boundaries and distinguish mapping keys from data. Add a positive control containing this script alongside a correctly pinned real action; retain all existing negative controls.

## Tauri manifest rewrite and CI

The fix report describes expanding `tauri-build = "2"` and `tauri = "2.12"` into inline tables with the same versions and empty feature lists. An independent in-memory TOML parse and normalization confirms those two representations have identical dependency meaning. No manifest was changed for this check. Both `src-tauri/Cargo.toml` and `Cargo.lock` currently have no Git diff.

Cargo's installed `cargo build --help` describes `--locked` as `Assert that Cargo.lock will remain unchanged`. It does not require an unmodified `Cargo.toml` or a clean Git worktree. Accordingly, this equivalent shorthand expansion does not itself invalidate a locked build. This is a semantic assessment; an additional real build with `--locked` was explicitly not run. The current bundle invocation does not pass Cargo `--locked`; pinning the npm CLI and freezing Cargo dependency resolution are separate controls. The prior bundle invocation also omitted that Cargo flag.

If a locked bundle is required, the installed CLI's help documents forwarding runner arguments after `--`, so Cargo's flag belongs after that separator. Adding it would still not prevent Tauri from rewriting the manifest.

The current bundle job's later steps (`ci.yml:108-119`) execute the built application's self-test and upload artifacts. Neither asserts a clean source tree, and the bundle cache has `save-if: false`. Other jobs use separate checkouts. Therefore the rewrite has **no identified current CI failure consequence**. A future same-checkout `git diff --exit-code` or equivalent clean-tree gate would fail after the rewrite unless those two dependencies are stored in Tauri's normalized form beforehand, or the generated changes are narrowly restored before that gate. The local restoration in the fix worker's report does not make CI restore them automatically.

## Full-diff assessment

- All production/test changes remain within the supply-chain batch: action pins, top-level read permission, locked npm CLI invocation, weekly Dependabot, exact CLI dependency and lock entries, and the new guard/tests.
- Current workflow/test SHA-256 values match the fix report. Dependabot and frontend manifest/lock hashes match the prior review. No action-pin or permission values changed since that review; their prior provenance checks were not rerun.
- Independently compared the current lockfile to HEAD: no pre-existing non-root package entry changed. Twelve new package entries comprise the CLI and its eleven optional platform binaries. The root entry additionally reconciles the two already-present CodeMirror/Lezer manifest dependencies.
- The remaining tracked diff is the parent-owned ledger and worker log. New briefs/reports record the batch workflow. No additional implementation change or new production defect was found beyond R1/R2.

## Executed checks

Rustup's `$HOME/.cargo/bin` was prepended to PATH. Gates ran in an `hc` terminal.

| Check | Result |
| --- | --- |
| `uv run pytest -q tests/test_ci_supply_chain.py` | **PASS**, 20 passed in 0.06 s |
| `docs/loop/gate.sh quick architecture` | **FAIL**, exit 1: fmt, workspace clippy, and all 11 dedicated architecture tests passed; the additional workspace name filter selected zero tests, triggering `filter 'architecture' matched no passing test`. |
| Original bypass reproductions | Flow mapping rejected; local action rejected; digest Docker accepted; mutable Docker rejected. `.yaml` discovery/rejection control passed in pytest. |
| Additional decoded-YAML controls | **FAIL** as documented in R1/R2: two bypasses and one false rejection. |
| `git diff --check` | **PASS** |

The required gate's failure is an invocation mismatch, not a failing architecture assertion: `gate.sh quick` already runs `cargo test -p quark-core --locked --test architecture`, while every extra argument becomes a test-name substring filter. The brief's extra `architecture` argument matches no test name. The gate script was not edited, and this exact requested command is not reported as passing.

The first exploratory single-line `run` example was invalid YAML and is not evidence for R2; the block-scalar example above was then parsed and reproduced successfully. CodeGraph was attempted first but reported no usable index; ordinary file inspection followed. No full suite, release bundle, cross-platform build, or live GitHub execution was performed.

Reviewed SHA-256 values:

```text
15cf2abf17e9ddc314e5e5ea6600f2777dff737ea4e06c2f4bd7fd4d273647ea  .github/workflows/ci.yml
eada67e1b7f73d16a4c240ede6193c4852a2b0887e678a23dc7a3462810502e7  .github/dependabot.yml
2fcca84360421376c6308e725e71812def81f19fee49e103e9292fa8f1bb13dd  frontend/package.json
c035aaf401f57c1294446de228b34eaf3bfb83fd7dea62fade47bf7d2c9c051d  frontend/package-lock.json
99f2859e3472fba86234d77fbf6c95342b293dffbdddf0b7e83e88aae0ad6811  tests/test_ci_supply_chain.py
f834a687ea180a6cec2d25482a02b3178d53868995e3cfcbd0ab965bf7ce5595  src-tauri/Cargo.toml
d576593c9b474c8d9ab56c406b01e71aac97d164e8ba45a6468a8b9c0cd7e984  Cargo.lock
```
