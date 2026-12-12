# SPL-22 T4b: the zero-test case (recheck P1-2)

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl22-t4b-recheck.md` (P1-2) and ledger row L100, which is binding.

**Task:** add the recheck's awk clause, the same place the existing TAP checks live. Then prove each case with scratch files in the scratchpad, never inside the repo:
- a file with zero tests fails;
- a skip fails;
- a todo fails;
- a failing test fails;
- the real file passes.

**Gate:**
- the npm script on WebKit;
- `uv run pytest tests/test_ci_supply_chain.py -q`.

**Report** `docs/loop/reports/spl22-t4b-fix2.md`.
