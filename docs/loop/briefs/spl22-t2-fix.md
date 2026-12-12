# SPL-22 T2: review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/loop/reports/spl22-t2-review.md`;
- ledger row L90, which is binding.

**Task:** fix P2-1, P2-2 and P2-4 as L90 describes. Write each test first and watch it fail, if the code allows. Leave P2-3 alone. Weaken no test.

**Gate:**
- `docs/loop/gate.sh quick`, with the filters from `docs/loop/reports/spl22-t2-code.md`;
- the new P2-1 test;
- the width cases with `QUARK_PERF_WIDTH=ratio`;
- `uv run pytest tests/test_ci_supply_chain.py -q`.

**Report** `docs/loop/reports/spl22-t2-fix.md`: changed files and gate output.
