# SPL-23 batch 4: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b4-review.md`, run as a fresh instance. Read it, then ledger row L60 and `docs/loop/reports/spl23-b4-fix1.md`.

1. Check that P2-1, P2-2 and P2-3 are fixed, and that the fix-1 tests aren't vacuous.
   - For P2-2, reproduce the original scenario: reopen a node during a result build that spills. The build must complete, and the folder must be removed afterwards.
2. Check the fix-1 diff for anything new, such as an `Arc` cycle that keeps spill folders alive for good.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b4-tests.md`;
- `cargo test -p quark-core --locked`.

Keep it to about 20 minutes.

**Report** `docs/loop/reports/spl23-b4-recheck1.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
