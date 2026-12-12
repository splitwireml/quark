# SPL-20: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl20-review.md`, run as a fresh instance. Read it, then ledger row L78 and `docs/loop/reports/spl20-fix1.md`.

1. Check that P2-1, P2-2 and P2-3 are fixed. Rerun the `>`/`>=` mutation on both checks, and confirm the no-file assertion now fails if a partial file is left.
2. Check the diff since the review for anything new.

**Gate:**
- `docs/loop/gate.sh quick`;
- the pytest commands for both backends.

Keep it to about 15 minutes.

**Report** `docs/loop/reports/spl20-recheck1.md`: a verdict, `ship` or `fix`.
