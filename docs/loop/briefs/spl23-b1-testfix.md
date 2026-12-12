# SPL-23 batch 1: test fix (ledger L34)

Read `docs/loop/briefs/_rules.md` first. Edit only `tests/test_ci_supply_chain.py`.

`test_no_floating_tauri_cli_fetch[package.json]` flags the line `"@tauri-apps/cli": "2.12.1"`. That's the exact pin the test wants, so this is a false positive.

Fix it as follows:
- For `package.json`, parse the JSON and assert that `@tauri-apps/cli`, wherever it appears in dependencies or devDependencies, has an exact `X.Y.Z` version (no `^`, `~`, `*` or range). Also assert that no npm script fetches it floating.
- Apply the line regex only to the workflow files.

Keep every other assertion as it is.

Prove that it still catches problems: temporarily set `"^2.12.1"` in package.json and confirm the test fails, then restore the file byte-for-byte. Do the same with a workflow line `npx @tauri-apps/cli@^2 build`.

**Gate:** `uv run pytest -q tests/test_ci_supply_chain.py`. Expect 8 of 8 pass on the current tree.

**Report** `docs/loop/reports/spl23-b1-testfix.md`.
