# SPL-22 T4b: recheck of the review fixes

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

Read `docs/loop/reports/spl22-t4b-review.md`, ledger row L99 and `docs/loop/reports/spl22-t4b-fix.md`.

**Check:**
- **P1-1:** a skip, a todo, zero tests or a failing test each fails the step through the npm script. Try each with a scratch file in the scratchpad, never inside the repo. The real file passes. A runner crash fails it, and a pipe never hides a failure.
- **P2-1:** the assertion catches a missing step and a missing env line.
- **New problems:** anything new in the uncommitted diff, excluding `docs/loop`.

**Gate:**
- the npm script on WebKit;
- `uv run pytest tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`.

**Report** `docs/loop/reports/spl22-t4b-recheck.md`, with a verdict: `ship` or `fix`.
