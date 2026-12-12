# SPL-24 T2: recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Read `docs/loop/reports/spl24-t2-review.md` (the findings), ledger row L107 (the ruling) and `docs/loop/reports/spl24-t2-fix.md`.

**Check:**
- Is P1-1 fixed as L107 rules? Filtered, unsorted pages return the plain display SQL, on the dataset and `/sql`. Sorted and deduped requests keep the numbered display. Rerun the review's saved-View timing probe (debug, median of 5) and confirm the pre-T2 figure is back.
- Rerun the fix's mutation in a scratch worktree, and confirm the new test goes red. Then remove the worktree.
- The fix removed blank lines to keep `relation/builder.rs` under the 250-line architecture cap. Is the file still readable, or should a helper move out? Say so as a P3 if it should.
- Did the fix add anything new that's wrong?

**Gate:** the fix report's gate list.

**Report** `docs/loop/reports/spl24-t2-recheck.md`, with a verdict: `ship` or `fix`.
