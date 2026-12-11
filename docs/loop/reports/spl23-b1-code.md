# SPL-23 batch 1: CI supply chain implementation

Worker: `spl23-b1-code`. Branch: `rust-desktop/macos-backlog`. Findings: SEC-1, SEC-2.

Status: implementation complete; pytest currently blocked by a test false positive reported to the coordinator. Tests were not changed by this worker. No commit or push.

## Changes

All 16 `uses:` references in `.github/workflows/ci.yml` now use full commit SHAs with exact version comments. The workflow grants only top-level `contents: read`; no job needs extra permissions. Added weekly `github-actions` updates in `.github/dependabot.yml`.

| Action | Previous tag | Version comment | Commit SHA |
| --- | --- | --- | --- |
| actions/checkout | v4 | v4.4.0 | `11d5960a326750d5838078e36cf38b85af677262` |
| actions/setup-node | v4 | v4.4.0 | `49933ea5288caeca8642d1e84afbd3f7d6820020` |
| Swatinem/rust-cache | v2 | v2.9.3 | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |
| astral-sh/setup-uv | v5 | v5.4.2 | `d4b2f3b6ecc6e67c4457f6d3e41ec42d3d0fcb86` |
| actions/upload-artifact | v4 | v4.6.2 | `ea165f8d65b6e75b540449e92b4886f43607fa02` |

Resolved with `gh api repos/<owner>/<repo>/git/ref/tags/<tag>` for both existing and exact version tags. Annotated tags were dereferenced with `gh api repos/<owner>/<repo>/git/tags/<sha>` until their commit objects:

- rust-cache v2: tag object `e9d7b9f1e587218970671bac74e5511ed9506e6a`; v2.9.3: `2201cc584a476d1b508be977bbe4b7d1c7a52e9c`; both resolve to the table's commit.
- setup-uv v5: tag object `e58605a9b6da7c637471fab8847a5e5a6b8df081`; resolves to the table's commit, which v5.4.2 references directly.

Installed with `npm install --save-dev --save-exact @tauri-apps/cli@2.12.1`. The manifest and lockfile both pin **2.12.1**, matching the `tauri` crate in `Cargo.lock`; the CLI lock entry has its integrity hash. No existing non-root lockfile package entry changed. The bundle job runs `npm ci`, then `npx tauri --version` and `npx tauri build` from `frontend`.

## Gate tails

`export PATH="$HOME/.cargo/bin:$PATH"` applied to all gate invocations.

`uv run pytest -q tests/test_ci_supply_chain.py` — FAIL, test defect:

```text
FAILED tests/test_ci_supply_chain.py::test_no_floating_tauri_cli_fetch[package.json]
package.json:21: "@tauri-apps/cli": "2.12.1",
1 failed, 7 passed in 0.01s
```

The regex interprets the JSON dependency key as a bare package fetch, even though its value is the required exact version. Reported through `hc send t1ct`; awaiting test-owner correction. No workaround or test weakening applied.

`cd frontend && npm ci && npm test && npm run build` — PASS:

```text
added 74 packages, and audited 75 packages in 1s
5 vulnerabilities (1 moderate, 4 high)
# tests 156
# pass 156
# fail 0
# cancelled 0
# skipped 0
# todo 0
✓ built in 1.62s
```

npm reports the existing dev-tool advisories; dependency advisory remediation is outside this batch. Vite reports its existing chunk-size warning.

`cd frontend && npx tauri --version` — PASS:

```text
tauri-cli 2.12.1
```

`docs/loop/gate.sh quick` — PASS (fmt, workspace clippy, architecture):

```text
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
== GATE PASSED
```

`git diff --check` — PASS.

CI was not run; the next push must verify action execution, runner permissions and cross-platform bundles. Full suite not requested or run. Parent-owned dirty files were preserved.
