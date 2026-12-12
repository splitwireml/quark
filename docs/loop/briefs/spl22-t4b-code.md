# SPL-22 T4b, prefetch keyed on the page's own request: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/loop/reports/spl22-t4-recheck.md` (P2-1 and P2-2);
- ledger row L98, which is binding;
- `docs/loop/reports/spl22-t4b-tests.md`.

**Task:**
1. **Key `fetchPageBackground` and `fetchSnapshot` on `resultRequest`,** the request that produced the page on screen, the same way T4's follow-up is keyed. Check it against `resultRequest`, not the live controls. Make the two new browser tests pass without weakening them.
2. **Wire `null-fractions-browser.mjs` into `gate.sh full` and CI's live job, on WebKit,** which passes 3/3 per the report. Keep SHA pins and the CI YAML guards green, and update any pinned `run:` string test.

**Gate:**
- `docs/loop/gate.sh quick`;
- the browser file on WebKit;
- the frontend tests and check;
- `uv run pytest tests/test_ci_supply_chain.py -q`.

**Report** `docs/loop/reports/spl22-t4b-code.md`.
