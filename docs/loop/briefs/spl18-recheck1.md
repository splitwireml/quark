# SPL-18: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

You are the same reviewer role as `docs/loop/reports/spl18-review.md`, run as a fresh instance. Read it, then ledger row L81 and `docs/loop/reports/spl18-fix1.md`.

1. **P1-1:** rerun the failure scenario by hand in the live app (version switch, group-by, SQL without the column). The saved choice must survive every one, and must save again after a real edit.
2. **P2-1 and P2-2:** the single-statement count. The ordinal matches the order Next visits, including when the numbered table is `Building`. Check Python and Rust parity.
3. **P2-3 to P2-7:** each fixed as L81 decides. Check the `trailingOverlay` decision and its reasoning.
4. Check the diff since the review for anything new.

**Gate:**
- `docs/loop/gate.sh quick`;
- `npm test` and `npm run check`;
- the live `polish` and `panels` passes;
- the Find parity pytest.

Keep it to about 25 minutes.

**Report** `docs/loop/reports/spl18-recheck1.md`: a verdict, `ship` or `fix`.
