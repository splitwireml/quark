# SPL-22 T2: recheck of the review fixes

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

Read `docs/loop/reports/spl22-t2-review.md`, ledger row L90 and `docs/loop/reports/spl22-t2-fix.md`.

**Check:**
- P2-1, P2-2 and P2-4 are really fixed.
- Each new guard fails when its fix is removed. Mutate, run, then restore.
- The fixes introduce nothing new, above all no input the classifier now accepts that the review's equivalence argument doesn't cover.
- The uncommitted diff, excluding `docs/loop`.

**Gate:**
- `docs/loop/gate.sh quick`, with the filters from the fix report;
- the late-row 2M guard.

**Report** `docs/loop/reports/spl22-t2-recheck.md`, with a verdict: `ship` or `fix`.
