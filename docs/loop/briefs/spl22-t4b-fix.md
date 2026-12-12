# SPL-22 T4b: review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `docs/loop/reports/spl22-t4b-review.md` and ledger row L99, which is binding.

**Task:** fix P1-1 and P2-1 as L99 describes. Use the smallest change that works.
- **P1-1:** prove that a scratch `test.skip` (or todo) makes the npm script fail, and that the real file passes. Delete the scratch file afterwards.
- **P2-1:** the new assertion fails when the step or its env line is removed.

**Gate:**
- the npm script on WebKit;
- `uv run pytest tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`.

**Report** `docs/loop/reports/spl22-t4b-fix.md`.
