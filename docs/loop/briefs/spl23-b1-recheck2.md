# SPL-23 batch 1: recheck round 2

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report.

You are the same reviewer role as `docs/loop/reports/spl23-b1-recheck1.md`, run as a fresh instance. Read it, then ledger row L36 and `docs/loop/reports/spl23-b1-fix2.md`.

1. Check that finding 2 is fixed, including the escaped and explicit keys, and that the `run:` block false positive is gone. Rerun your reproductions.
2. Try YAML-level bypasses you haven't tried yet:
   - anchors and aliases;
   - flow mappings;
   - multi-document files;
   - a `uses` that isn't a string.
3. Confirm the other checks still behave as before.

**Gate:**
- `uv run pytest -q tests/test_ci_supply_chain.py`;
- `docs/loop/gate.sh quick`, with no filter.

**Report** `docs/loop/reports/spl23-b1-recheck2.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
