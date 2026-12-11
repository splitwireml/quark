# SPL-25 locks, step 4: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only**: do not edit any file except your report.

**Scope:** the uncommitted diff in this worktree (`git diff`, plus the files it touches). It moves slow work out of the catalog lock:
- `register_source` drops the old workspace engine and queues the import only after it releases the lock;
- `source_path` canonicalizes outside the lock;
- it adds `#[cfg(test)]` pause-point seams and three `catalog_is_free_while_*` tests.

Context: deviation items 37 and 48 in `docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md`, spec §2 in `docs/plans/2026-10-08-rust-desktop-parity-design.md`, and the reports `docs/loop/reports/spl25-locks-tests.md` and `spl25-locks-code.md`.

Look for:
1. Races opened by releasing the lock earlier: a source removed, replaced or re-registered in between, a duplicate import, an engine dropped while another thread reopens it.
2. Behaviour changes visible through the API.
3. Tests that would pass on the old code, or that can hang.
4. Seams that leak into non-test builds.
5. Simpler alternatives.

**Report** `docs/loop/reports/spl25-locks-review.md`: ranked findings, P0 (wrong or unsafe) / P1 (should fix before commit) / P2 (minor). Give each an ID (R1, R2 …), file:line, a concrete failure scenario, and a suggested fix. End with a verdict: `ship` or `fix`.
