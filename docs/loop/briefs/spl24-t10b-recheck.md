# SPL-24 T10b: security recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Read:
- `docs/loop/reports/spl24-t10b-review.md` (the findings);
- ledger row L126 (the rulings);
- `docs/loop/reports/spl24-t10b-fix.md`.

**Check:**
- Is each of P2-1, P3-1, P3-2, P3-3 and P3-4 fixed as L126 rules?
- **The new `data/links/<uuid>` folder.** It's a new folder that is now on allowlists:
  - Can an engine reach another engine's links folder, its link, or the upload itself?
  - Can SQL plant a file at a future link name, or race link creation?
  - Is the folder removed on drop and cleared at startup, including after a crash?
  - Could the startup cleanup delete a live engine's folder, for example a second app instance? Rate that.
  - Is `.wal` beside a database link private to the engine?
- **The ctime-free fingerprint.** Can a stale response be served after an upload legitimately changes, through re-upload or replace of the same name? Size, mtime, inode and a re-key must still catch every legitimate change.
- In a scratch worktree, rerun two of the fix report's mutants and confirm their named tests go red. Then remove the worktree.
- Does the fix add anything new that's wrong?

**Gate:** the fix report's gate line.

**Report** `docs/loop/reports/spl24-t10b-recheck.md`, with a verdict: `ship` or `fix`.
