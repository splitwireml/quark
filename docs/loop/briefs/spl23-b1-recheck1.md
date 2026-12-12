# SPL-23 batch 1: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report.

You are the same reviewer role as `docs/loop/reports/spl23-b1-review.md`, run as a fresh instance. Read it, then ledger row L35 and `docs/loop/reports/spl23-b1-fix1.md`.

1. Check that each of the three findings is fixed. Rerun your bypass reproductions.
2. A real `tauri build` rewrites `src-tauri/Cargo.toml` shorthand dependencies, and the fix worker reverted that locally. Does that rewrite affect CI? Consider a `--locked` build and any later step that needs a clean tree.
3. Check the full uncommitted diff for anything new.

**Gate:**
- `uv run pytest -q tests/test_ci_supply_chain.py`;
- `docs/loop/gate.sh quick architecture`.

Skip the real build: the fix worker ran it, and its log is in their report.

**Report** `docs/loop/reports/spl23-b1-recheck1.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
