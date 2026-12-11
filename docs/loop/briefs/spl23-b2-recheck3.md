# SPL-23 batch 2: recheck round 3

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b2-recheck2.md`, run as a fresh instance. Read it, then ledger rows L42 and L43, and the reports `docs/loop/reports/spl23-b2-fix3.md` and `spl23-b2-fix4.md`.

1. Rerun P1-a (all the desync probes), P1-b (`uniqueCount`), P2-b and the `workbook.xml` limit. Keep each probe's peak memory under 2 GiB.
2. **L42's stopping rule.** Spend a bounded effort, about 30 minutes of probing, on new ways to throw the scan out of step with calamine's readers. Report what you find. Don't keep digging past that. If something is found, the orchestrator will apply the stopping rule.
3. Check that the differential test would have caught the recheck-2 probes.
4. **Gate:**
   - `docs/loop/gate.sh quick workbook_check oversized_workbook`;
   - `cargo test -p quark-core --locked`, the full run. Report the totals.

Out of scope: N1, P1-c and SEC-18 (batch 2b), and P2-a (accepted).

**Report** `docs/loop/reports/spl23-b2-recheck3.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
