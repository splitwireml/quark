# SPL-24 T10a: security recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Read `docs/loop/reports/spl24-t10a-review.md` (the findings), ledger row L123 (the rulings) and `docs/loop/reports/spl24-t10a-fix.md`.

**Check:**
- Is each of P1-1, P2-1, P2-2, P3-1, P3-2 and P3-4 fixed as L123 rules?
- In a scratch worktree, rerun both mutants (the workbook seal removed, the startup seal removed) and confirm the named tests go red. Then remove the worktree.
- With the Windows fallback gone, is there any path left that unseals a shared inode? Read the `#[cfg(windows)]` code that remains for compile and clippy errors. If you can, cross-check it as the review did, with a temporary `x86_64-pc-windows-msvc` target, and remove the target after.
- `attach_alias` now always replaces the name: any race or TOCTOU between remove and `hard_link` that lets an engine attach a file it planted?
- Did the fix add anything new that's wrong?

**Gate:** the fix report's gate list.

**Report** `docs/loop/reports/spl24-t10a-recheck.md`, with a verdict: `ship` or `fix`.
