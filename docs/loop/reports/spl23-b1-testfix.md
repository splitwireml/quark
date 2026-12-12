# SPL-23 batch 1: test fix report (worker spl23-b1-testfix, ledger L34)

## Change

Only `tests/test_ci_supply_chain.py` was edited.

- `test_no_floating_tauri_cli_fetch` keeps its parametrization, so the ids stay `[package.json]`, `[ci.yml]` and so on.
- For `frontend/package.json` the check now parses the JSON:
  - `dependencies` and `devDependencies`: if `@tauri-apps/cli` is present, its version must fullmatch `\d+\.\d+\.\d+`. `^`, `~`, `*`, ranges and `latest` fail.
  - `scripts`: the `FLOATING_TAURI_CLI` regex is applied to each script's text. A floating `npx @tauri-apps/cli ...` in a script fails.
- For workflow files the line regex is applied as before.
- The `FLOATING_TAURI_CLI` regex itself is unchanged. Two constants were added: `TAURI_CLI` and `EXACT_VERSION`.
- Every other test is unchanged.

## Gate

`uv run pytest -q tests/test_ci_supply_chain.py` on the current tree: **8 passed** (it was 7 passed, 1 failed, on `[package.json]`, before the fix).

## Proof the check still catches problems

The proofs ran on a scratch mirror in the scratchpad, not on the live tree. The code worker may be editing `package.json` and `ci.yml` in the same worktree. The mirror copied the test, `package.json`, `package-lock.json` and the workflows, and the real tree was never touched. SHA-256 hashes of `frontend/package.json` and `.github/workflows/*.yml` were taken before and after, and they match.

| Case | Edit in mirror | Result |
|---|---|---|
| 1 | `package.json` line 21 `"@tauri-apps/cli": "^2.12.1"` | `test_no_floating_tauri_cli_fetch[package.json]` FAILS, 1 failed / 7 passed. Restored, byte-identical. |
| 2 | `ci.yml` appended `- run: npx @tauri-apps/cli@^2 build` | `test_no_floating_tauri_cli_fetch[ci.yml]` FAILS, 1 failed / 7 passed. Restored, byte-identical. |
| 3 | `package.json` script `"dev": "npx @tauri-apps/cli dev"` (unpinned script) | `test_no_floating_tauri_cli_fetch[package.json]` FAILS, 1 failed / 7 passed. Restored. |
| after | mirror restored | 8 passed |

## Notes

- The first mirror run lacked `package-lock.json`, so `test_tauri_cli_is_in_lockfile_with_integrity` failed for a reason unrelated to the check. The mirror was rebuilt with the lockfile, and the table above is from that clean run.
- `dependencies`/`devDependencies` only, as the brief says. `optionalDependencies` and `peerDependencies` are not checked.
- Nothing committed. No other files touched.
