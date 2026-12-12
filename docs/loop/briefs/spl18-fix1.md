# SPL-18: fix round 1

Read `docs/loop/briefs/_rules.md` first, then `CLAUDE.md`, `docs/loop/reports/spl18-review.md` (P1-1 and P2-1 to P2-7) and ledger row L81, which is binding.

Fix each item as L81 decides. Each behaviour fix needs a test that fails before it; mutation-check the P1-1 test.
- **P1-1:** the `restoredFromMissing` guard, plus the live (or unit) test the review describes.
- **P2-1 and P2-2:** fold the Rust count into the single search statement (`MATERIALIZED` matches, as in Python). The ordinal then comes from the same numbering as `found.row`. Rerun the 1M × 10 timing.
- **P2-3, P2-4, P2-5 and P2-7:** as the review and L81 describe. Add tests where cheap: a unit test for the page-box width function, and a live step for the counter clearing after a filter.
- **P2-6:** decide whether to keep `trailingOverlay`, and justify it in the report.

**Gate:**
- `docs/loop/gate.sh quick`;
- `npm test` and `npm run check`;
- the live `polish` and `panels` passes, after rebuilding the dev server;
- the Find parity pytest on both backends;
- `cargo test -p quark-core --locked`.

List the changed files, and use literal paths for cleanup.

**Report** `docs/loop/reports/spl18-fix1.md`.
