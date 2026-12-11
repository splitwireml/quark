# SPL-23 batch 1, CI supply chain: failing tests

Read `docs/loop/briefs/_rules.md` first, then findings SEC-1 and SEC-2 and batch 1 in `docs/security/threat-model.md` and `docs/loop/reports/spl23-analysis.md`.

**Task:** write `tests/test_ci_supply_chain.py`, a plain-text pytest that reads `.github/workflows/*.yml` and `frontend/package.json` and `package-lock.json`. Change no production code. It asserts:
- every `uses:` is pinned to a 40-character hex SHA, with a trailing `# vX` comment allowed;
- each workflow has a top-level `permissions:`;
- no `npx --yes`, and no `@tauri-apps/cli@^`-style floating fetch;
- `@tauri-apps/cli` appears in `frontend/package-lock.json` with an `integrity` hash.

Check that it fails on the current files.

**Gate list:** `uv run pytest -q tests/test_ci_supply_chain.py`.

**Report** `docs/loop/reports/spl23-b1-tests.md`: the failure output and the gate list.
