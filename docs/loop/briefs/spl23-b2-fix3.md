# SPL-23 batch 2: fix round 3

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b2-recheck2.md` (its reproductions and fix proposals) and ledger row L42, which is binding.

Fix the following, each with a test that fails before your fix:
- **P1-a**, per the review's three-part fix:
  - Model `<f>` and `<v>` as children of the cell, closed at the same-name end tag at depth 0.
  - Honour `</c>` only when no child is open.
  - Open strings only where calamine does.
  - Never reset the count while calamine may still be joining. Fail closed on anything ambiguous.
  - Add the four probes as tests.
  - Add the **differential tag-soup test:** generate sequences with a deterministic seeded generator, no new dependency, a few hundred cases at 128 KiB against the small cap. Whenever `check` accepts, every value calamine returns must be at most the cap.
- **P1-b:** on `<sst>`, reject when `uniqueCount` exceeds `budget.part / 5`. Test it with the 1.5 KB repro shape. Keep it from aborting the test process: the test must fail cleanly before your fix, for example by asserting that the check rejects it, without calling calamine.
- **P2-b:**
  - pin calamine `=0.36.1`;
  - add a test asserting that `Cargo.lock` has exactly one `quick-xml` version that calamine uses, matching the direct dependency.

Not in this round: P1-c, N1 and SEC-18 (batch 2b), and P2-a (accepted).

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`, plus your filters;
- `cargo test -p quark-core --locked` (full).

No release builds.

**Report** `docs/loop/reports/spl23-b2-fix3.md`.
