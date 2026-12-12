# SPL-23 batch 1 review

Worker: `spl23-b1-review`. Branch: `rust-desktop/macos-backlog`. Verdict: **fix**.

Reviewed the uncommitted CI, Dependabot, frontend manifest/lockfile and supply-chain test changes against SEC-1/SEC-2. Production files and tests were not edited. The required gates pass, but an additional invocation of the locked CLI reproduces a bundle failure.

## Ranked findings

### 1. P1 — The new working directory prevents every bundle build from finding the app

**Location:** `.github/workflows/ci.yml:107-108`.

The CLI is installed in `frontend`, but the Tauri project is its sibling `src-tauri`. Running the build with `working-directory: frontend` does not discover that sibling. On the current tree, after the required successful `npm ci`:

```text
cd frontend && npx tauri build --no-bundle --debug
exit 134
Couldn't recognize the current folder as a Tauri project. It must contain a
`tauri.conf.json`, `tauri.conf.json5` or `Tauri.toml` file in any subfolder.
```

This fails during app discovery, before compilation or bundling, so the added flags do not account for the failure. The same CLI's `--version` succeeds without discovering an app, which explains why the prescribed gate misses it. `npx tauri info` from `frontend` has an empty App section; `./frontend/node_modules/.bin/tauri info` from the repository root discovers Quark and both Rust and JS versions.

**Fix:** invoke the installed CLI from the repository root, for example `node frontend/node_modules/@tauri-apps/cli/tauri.js build ${{ matrix.args }}`, with no frontend working-directory override. This also avoids platform differences in `.bin` shims. Verify actual app discovery/build, not only the CLI version. No corrected full build was run during this read-only review.

### 2. P2 — The action pinning guard silently skips executable action references

**Location:** `tests/test_ci_supply_chain.py:14,18,38-46`.

The line regex accepts a workflow containing `- {uses: actions/checkout@v4}` because it never recognizes the flow-style mapping. The unconditional `./` exemption also accepts a local composite reference without inspecting its `action.yml`/`action.yaml`; that composite can call mutable third-party actions. Only `*.yml` workflows are collected, so adding an executable `.yaml` workflow bypasses all workflow checks while the existing `ci.yml` keeps `test_workflows_exist` green.

Independent in-memory probes called the actual test function with the current workflow plus a separate valid job:

```text
floating flow-style step (- {uses: actions/checkout@v4}): PASS
local composite reference (- uses: ./.github/actions/probe): PASS
```

These are guard coverage defects; the current workflow itself has no such references. No probe files were added to the repository.

**Fix:** collect both workflow extensions, inspect local composite definitions recursively with cycle protection, and recognize these executable YAML forms or fail explicitly on unsupported forms. Add negative controls for each route. Preserve the existing tests and their failure coverage.

### 3. P2 — The action guard rejects correctly digest-pinned Docker actions

**Location:** `tests/test_ci_supply_chain.py:47-49`.

The test treats every nonlocal action as a Git commit reference. An immutable Docker action uses `docker://image@sha256:<64 hex>`, so its pin is neither 40 characters nor a Git SHA. An in-memory call to the actual checker rejects that correctly pinned shape with `actions not pinned to a 40-character SHA`. The control `docker://alpine:latest` also fails, as it should. The digest probe validates syntax handling, not the existence of a particular image digest.

**Fix:** classify `docker://` references separately, accept a complete immutable SHA-256 digest, and continue rejecting mutable tags. Add both positive and negative controls. This resolves the remaining false-positive class explicitly called out by the review brief.

## Checks that passed

### SHA provenance

All 16 workflow references correspond to these five unique pairs. Each exact comment tag was independently resolved with `gh api repos/<owner>/<repo>/git/ref/tags/<tag>`. Annotated tags were dereferenced through `git/tags/<sha>` until a commit was reached.

| Action | Comment tag | Verified commit |
| --- | --- | --- |
| actions/checkout | v4.4.0 | `11d5960a326750d5838078e36cf38b85af677262` |
| actions/setup-node | v4.4.0 | `49933ea5288caeca8642d1e84afbd3f7d6820020` |
| Swatinem/rust-cache | v2.9.3 | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |
| astral-sh/setup-uv | v5.4.2 | `d4b2f3b6ecc6e67c4457f6d3e41ec42d3d0fcb86` |
| actions/upload-artifact | v4.6.2 | `ea165f8d65b6e75b540449e92b4886f43607fa02` |

`rust-cache` v2.9.3 resolves first to annotated tag object `2201cc584a476d1b508be977bbe4b7d1c7a52e9c`, then to the listed commit. The other four exact version refs resolve directly to commits. All matched.

### Permissions

Static review found no operation requiring broader `GITHUB_TOKEN` permissions. All six jobs inherit `contents: read`; none overrides it. There are no artifact download, release publication, check-writing or comment-writing steps. Artifact upload and cache operations use the Actions runtime service; they do not require granting repository write permission. The pinned upload-artifact, setup-node cache-save and setup-uv cache-save bundles were fetched read-only with `gh api` and contain `ACTIONS_RUNTIME_TOKEN` handling. The rust-cache action uses its GitHub cache provider. GitHub's [setup-node documentation](https://github.com/actions/setup-node#recommended-permissions) recommends `contents: read`.

This is a static compatibility assessment, not a live GitHub runner result. No workflow was dispatched. The separate bundle failure above is unrelated to token permissions.

The permission test currently checks only key presence: in-memory probes of `permissions: write-all`, an empty `permissions:` and `contents: write` all pass. That meets the original key-presence test description but does not enforce least privilege; do not treat its passing result as proof of the permission values.

### CLI and lockfile

The manifest and lockfile pin CLI 2.12.1, including integrity and optional platform packages. `Cargo.lock:4405-4406` resolves the `tauri` crate to 2.12.1, within `src-tauri/Cargo.toml`'s 2.12 requirement. No pre-existing non-root lockfile package entry changed. The root lock entry additionally reconciles the already-present CodeMirror language and Lezer highlight manifest dependencies.

### Dependabot

Ruby's YAML parser successfully decoded the config as version 2 with one `github-actions` update entry, directory `/`, and weekly schedule. Those keys and values match GitHub's [Dependabot options reference](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference). This is configuration validation, not evidence of a Dependabot update run.

## Executed gates and limits

All commands used rustup first on PATH.

| Command | Result |
| --- | --- |
| `uv run pytest -q tests/test_ci_supply_chain.py` | PASS: 8 passed |
| `cd frontend && npm ci && npx tauri --version` | PASS: 74 packages installed; `tauri-cli 2.12.1` |
| `docs/loop/gate.sh quick` | PASS: fmt, workspace clippy, 11 architecture tests |
| `git diff --check` | PASS |
| `cd frontend && npx tauri build --no-bundle --debug` | FAIL: exit 134, app discovery panic |

`npm ci` reported 5 advisories (1 moderate, 4 high); no dependency remediation was attempted. The full suite and cross-platform release bundles were not run. A first probe with system Python lacked pytest; it was rerun successfully using `uv run python`. CodeGraph was attempted first but reported that no usable index exists; ordinary file inspection followed.

Reviewed file SHA-256 values:

```text
baf64a5fbfd89aad75f53ffce2ce812a24373acb316812af995e981aeae0a396  .github/workflows/ci.yml
eada67e1b7f73d16a4c240ede6193c4852a2b0887e678a23dc7a3462810502e7  .github/dependabot.yml
2fcca84360421376c6308e725e71812def81f19fee49e103e9292fa8f1bb13dd  frontend/package.json
c035aaf401f57c1294446de228b34eaf3bfb83fd7dea62fade47bf7d2c9c051d  frontend/package-lock.json
90269d2bd5c0e14c4a12b3d6a686e7ae457131aaa3747934913b1468ae776ad7  tests/test_ci_supply_chain.py
```
