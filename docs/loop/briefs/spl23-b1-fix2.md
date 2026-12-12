# SPL-23 batch 1: fix round 2

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b1-recheck1.md` and ledger rows L35 and L36. Both are binding.

**Task:** rewrite the action-pinning guard in `tests/test_ci_supply_chain.py` to parse YAML (L36):
- parse with `yaml.safe_load`;
- collect every `uses` value under `jobs.<id>.uses` and `jobs.<id>.steps[*].uses`;
- apply the L35 rules to each: `owner/repo[/path]@<40-hex>`, or `docker://…@sha256:<64 hex>`; anything else fails.

Keep every existing negative and positive control. Add the recheck's escaped-key and explicit-key bypasses as controls that must fail, and its `run:` block case as one that must pass.

The other checks (permissions, npx, the CLI pin) keep their current behaviour.

**Gate:**
- `uv run pytest -q tests/test_ci_supply_chain.py`;
- `docs/loop/gate.sh quick`, with no filter.

**Report** `docs/loop/reports/spl23-b1-fix2.md`.
