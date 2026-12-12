# SPL-23 batch 1: failing tests (CI supply chain)

Worker: spl23-b1-tests. Brief: `docs/loop/briefs/spl23-b1-tests.md`. Findings: SEC-1, SEC-2.

## Wrote

- `tests/test_ci_supply_chain.py`: plain-text pytest, stdlib only (`re`, `json`, `pathlib`). No production code changed. Nothing committed.

Checks, one test each:

1. `test_every_action_is_pinned_to_a_full_sha[ci.yml]`: every `uses:` ref ends in `@` plus 40 lowercase hex. Trailing `# vX` comments allowed. Local `./` actions skipped.
2. `test_workflow_sets_top_level_permissions[ci.yml]`: a column-0 `permissions:` key exists.
3. `test_no_npx_auto_yes[...]`: no `npx --yes` or `npx -y`, over the workflows and `frontend/package.json`.
4. `test_no_floating_tauri_cli_fetch[...]`: no `@tauri-apps/cli` without an exact `x.y.z`, over the same files.
5. `test_tauri_cli_is_in_lockfile_with_integrity`: `frontend/package-lock.json` has `packages["node_modules/@tauri-apps/cli"]` with a non-empty `integrity`.

Also `test_workflows_exist`, which guards against an empty glob.

## Gate list

`uv run pytest -q tests/test_ci_supply_chain.py`

## Run on current files

Command: `uv run pytest -q tests/test_ci_supply_chain.py` (with `~/.cargo/bin` first on PATH).

```
FAILED tests/test_ci_supply_chain.py::test_every_action_is_pinned_to_a_full_sha[ci.yml]
FAILED tests/test_ci_supply_chain.py::test_workflow_sets_top_level_permissions[ci.yml]
FAILED tests/test_ci_supply_chain.py::test_no_npx_auto_yes[ci.yml] - Assertio...
FAILED tests/test_ci_supply_chain.py::test_no_floating_tauri_cli_fetch[ci.yml]
FAILED tests/test_ci_supply_chain.py::test_tauri_cli_is_in_lockfile_with_integrity
5 failed, 3 passed in 0.03s
```

The 3 passing tests are `test_workflows_exist`, `test_no_npx_auto_yes[package.json]` and `test_no_floating_tauri_cli_fetch[package.json]`. Each passes today, as it should.

Failure detail:

- Pinning (16 hits, matching SEC-2's count): `ci.yml:21` `actions/checkout@v4`, `:27` `actions/setup-node@v4`, `:34` `Swatinem/rust-cache@v2`, `:42` `astral-sh/setup-uv@v5`, `:53`, `:81`, `:91`, `:98`, `:110` `actions/upload-artifact@v4`, `:119`, `:120`, `:132`, `:133`, `:147`, `:148`, `:155`.
- Permissions: `ci.yml has no top-level permissions: key`.
- npx: `ci.yml:102: - run: npx --yes @tauri-apps/cli@^2.12 build ${{ matrix.args }}`. The floating-fetch test fails on the same line.
- Lockfile: `frontend/package-lock.json has no node_modules/@tauri-apps/cli entry`.

Each failure matches the SEC-1 and SEC-2 "fails today" evidence in `docs/security/threat-model.md`.

## Notes for the fix worker

- The `npx` and floating-fetch checks read `ci.yml:102`. Replacing it with the installed binary (`npx --yes` dropped, `tauri` from `node_modules/.bin`) clears both.
- `@tauri-apps/cli` must be an exact-version devDependency in `frontend/package.json`, then `npm install` updates the lockfile with `integrity`. The version must match the `tauri` crate minor (2.12.x).
- Pins for the 16 `uses:` refs need full SHAs. The fix worker has to resolve them; no network was used here.
- `workers-log.md` was not touched (outside this brief's files). The orchestrator logs this worker's line.
