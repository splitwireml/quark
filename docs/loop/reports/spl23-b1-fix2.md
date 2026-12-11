# SPL-23 batch 1: fix round 2

Worker: `spl23-b1-fix2`. Branch: `rust-desktop/macos-backlog`. Result: **PASS**.

Read the loop rules, recheck report, and binding ledger rows L35/L36. Changed only `tests/test_ci_supply_chain.py` and this report. Existing parent-owned changes were preserved. CodeGraph was attempted first; it reported no usable index, so ordinary inspection followed. No agents were started.

The action guard now parses each workflow with `yaml.safe_load` and checks decoded `uses` values at both `jobs.<id>.uses` and `jobs.<id>.steps[*].uses`. Each reference must match `owner/repo[/path]@<40 hex>` or `docker://…@sha256:<64 hex>`; local actions, mutable references, unrecognized forms, and non-string values fail. Failure messages identify the workflow and mapping location.

All prior negative and positive controls remain, with their snippets embedded in actual workflow mappings. Added the recheck's escaped-key and explicit-key negative controls, a positive `run:` block containing mutable-looking action text alongside a pinned real action, and reusable-job controls for a pinned reference, mutable reference, local reference, and null value. Permissions, npx, and CLI-pin checks retain their previous code and behavior.

Executed with rustup's `$HOME/.cargo/bin` first on PATH, in an `hc` terminal:

| Check | Result | Evidence |
| --- | --- | --- |
| `uv run pytest -q tests/test_ci_supply_chain.py` | **PASS**, 27 passed in 0.04 s | `/tmp/spl23-b1-fix2-pytest.log` |
| `docs/loop/gate.sh quick` (no filter) | **PASS**, exit 0; fmt, workspace clippy, all 11 architecture tests passed | `/tmp/spl23-b1-fix2-quick.log` |
| `git diff --check` | **PASS** | Exit 0 |

SHA-256 after verification:

```text
d025777dd399da5be71843f4e8102df36d26ee630f7e07454b5f54dbd2eaa2fc  tests/test_ci_supply_chain.py
15cf2abf17e9ddc314e5e5ea6600f2777dff737ea4e06c2f4bd7fd4d273647ea  .github/workflows/ci.yml
f834a687ea180a6cec2d25482a02b3178d53868995e3cfcbd0ab965bf7ce5595  src-tauri/Cargo.toml
d576593c9b474c8d9ab56c406b01e71aac97d164e8ba45a6468a8b9c0cd7e984  Cargo.lock
```

No full suite, real bundle, or live GitHub execution was run. This verifies reference syntax and the scoped local gates; it does not verify remote action/digest availability.
