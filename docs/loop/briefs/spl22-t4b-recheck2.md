# SPL-22 T4b: second recheck (the zero-test case)

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files in the scratchpad.

Read `docs/loop/reports/spl22-t4b-recheck.md`, ledger row L100 and `docs/loop/reports/spl22-t4b-fix2.md`.

**Check:** run each case through the npm script, using scratch files outside the repo.
- These must fail: zero tests; a skip; a todo; a failing test; a crash; a passing test followed by `process.exit(3)`.
- The real file must pass on WebKit.
- The new clause can't match a real passing run in any way.
- The uncommitted diff, excluding `docs/loop`, introduces nothing new.

**Gate:**
- the npm script on WebKit;
- `uv run pytest tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`.

**Report** `docs/loop/reports/spl22-t4b-recheck2.md`, with a verdict: `ship` or `fix`.
