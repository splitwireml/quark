# SPL-23 batch 1: recheck round 2

Worker: `spl23-b1-recheck2`. Branch: `rust-desktop/macos-backlog`. Verdict: **ship**.

Read-only review apart from this report. Read the worker rules, round-1 recheck, binding ledger L35/L36, and fix-2 report. Inspected the current checker and reran independent in-memory reproductions against its actual functions. CodeGraph was attempted first; it reported no usable index, so ordinary inspection followed. No source or tests were changed, and no agents were started.

## Findings

| Finding | Status | Current evidence |
| --- | --- | --- |
| Original 1: bundle working directory | **fixed** | `.github/workflows/ci.yml:107` still invokes the installed CLI through Node from the repository root. Workflow hash is unchanged from the preceding review. The prior real build evidence was not rerun in this recheck. |
| Original 2 / recheck R1: action-check bypasses, including escaped and explicit keys | **fixed** | `tests/test_ci_supply_chain.py:47-61` parses YAML and checks decoded references at job and step locations. Both original mutable-key reproductions now raise `AssertionError`; corresponding SHA-pinned variants pass. Flow-style, local-action, and `.yaml` controls also pass. |
| Original 3: digest-pinned Docker false positive | **fixed** | A 64-hex SHA-256 Docker reference passes; mutable and 63-hex references fail. |
| Recheck R2: shell block mistaken for action references | **fixed** | Literal and folded `run:` blocks containing `echo "uses: actions/checkout@v4"`, alongside a genuinely pinned action, pass. The checker walks mapping entries rather than scalar contents. |

**New ranked findings: none.** No open findings in this scoped recheck.

## Independent YAML probes

Executed **48 cases, zero unexpected outcomes** using `uv run python` with `runpy.run_path("tests/test_ci_supply_chain.py")`. Each probe replaced only the loaded function's global `read` callback with an in-memory document, called `test_every_action_is_pinned_to_a_full_sha`, and restored the callback afterward. No workflow probe files were written or dispatched. Single-document examples were parsed before checking; the multi-document examples intentionally exercise parser rejection.

| Probe group | Observed behavior |
| --- | --- |
| Escaped `"us\u0065s"` and explicit `? uses` keys | Mutable references reject; full-SHA references pass. |
| Literal `run: \|` and folded `run: >-` scalars containing mutable-looking action text | Pass with a pinned real action. |
| Flow step mapping, wholly flow-style workflow, and reusable-job flow mapping | Mutable references reject; pinned whole-workflow control passes. |
| Anchored scalar value and anchored step mapping, consumed through aliases | Mutable references reject; pinned counterparts pass. |
| Aliased steps sequence, job mapping, complete jobs mapping, and `uses` key | Mutable references reject. |
| YAML merge key importing a `uses` mapping | Mutable reference rejects; pinned reference passes. This tests the local parser/checker only, not GitHub support for merge keys. |
| Two documents, mutable reference in first or second; empty first document followed by mutable workflow | All reject with PyYAML `ComposerError` at `safe_load`, so no second document is silently skipped. These are parser failures, not the custom unpinned-reference assertion. |
| Non-string `uses`, independently at step and job level | `null`, `false`, integer, float, empty list, empty mapping, populated list, and populated mapping all reject with `AssertionError`. |
| Local action, Docker mutable tag, Docker truncated digest | Reject. Full Docker digest passes. |
| Prior reproductions appended as a separate job to the actual current workflow | Escaped/explicit mutable keys reject; escaped/explicit pinned keys pass; literal `run:` example passes. |

Representative alias and multi-document inputs used:

```yaml
ref: &ref {uses: actions/checkout@v4}
jobs:
  probe:
    runs-on: ubuntu-latest
    steps:
      - *ref
```

```yaml
jobs:
  probe:
    steps:
      - uses: actions/checkout@aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
---
jobs:
  probe:
    steps:
      - uses: actions/checkout@v4
```

## Other checks

Executed **23 additional in-memory regression controls, zero unexpected outcomes**, through the actual existing checker functions:

- Top-level permissions present passes; absent or only nested fails.
- Ordinary `npx tauri --version` passes; `npx --yes` and `npx -y` fail.
- Workflow CLI fetch with exact `2.8.4` passes; unversioned or bare-major fetch fails.
- Both dependency sections accept exact `2.8.4` and reject caret, tilde, and bare-major versions.
- Manifest scripts accept an exact CLI fetch and reject `latest` or unversioned fetches.
- Lock entry with an integrity value passes; missing integrity or missing package entry fails. This confirms the existing presence check, not cryptographic validation of the value.

The pytest suite also reran `.yml`/`.yaml` discovery and the reusable-job controls. Workflow, Dependabot, frontend manifest/lock, and Cargo hashes match the preceding review; checker hash matches fix-2.

## Required gates

Rustup's `$HOME/.cargo/bin` was prepended to PATH. Both gates ran sequentially in the `hc` terminal `t1j3` (`spl23-b1-recheck2-gates`), whose combined command exited **0**. Output was independently read with `hc read`.

| Command | Result |
| --- | --- |
| `uv run pytest -q tests/test_ci_supply_chain.py` | **PASS**, 27 passed in 0.03 s. |
| `docs/loop/gate.sh quick` (no filter) | **PASS**, exit 0: fmt, workspace clippy, all 11 architecture tests; `GATE PASSED`. |
| `git diff --check` | **PASS**, exit 0. |

No full suite, real bundle, cross-platform build, or live GitHub execution was run. This verdict covers the requested local guard recheck and gates; remote action/digest availability and runtime execution remain outside this check.

Reviewed SHA-256 values:

```text
d025777dd399da5be71843f4e8102df36d26ee630f7e07454b5f54dbd2eaa2fc  tests/test_ci_supply_chain.py
15cf2abf17e9ddc314e5e5ea6600f2777dff737ea4e06c2f4bd7fd4d273647ea  .github/workflows/ci.yml
eada67e1b7f73d16a4c240ede6193c4852a2b0887e678a23dc7a3462810502e7  .github/dependabot.yml
2fcca84360421376c6308e725e71812def81f19fee49e103e9292fa8f1bb13dd  frontend/package.json
c035aaf401f57c1294446de228b34eaf3bfb83fd7dea62fade47bf7d2c9c051d  frontend/package-lock.json
f834a687ea180a6cec2d25482a02b3178d53868995e3cfcbd0ab965bf7ce5595  src-tauri/Cargo.toml
d576593c9b474c8d9ab56c406b01e71aac97d164e8ba45a6468a8b9c0cd7e984  Cargo.lock
```
