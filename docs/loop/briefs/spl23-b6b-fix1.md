# SPL-23 batch 6b: fix round 1

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `docs/loop/reports/spl23-b6b-review.md` (N1 and P2-a to P2-c, with their fixes) and ledger row L71, which is binding.

Each fix needs a test that fails before the fix. Mutation-check each test.
- **N1:** add a depth counter in `check.rs` `parse` (`Start` adds 1, `End` subtracts 1). Past 1,000, fail with `WorkbookTooLarge`.
  - Test: a sheet nested deeper than the cap is rejected, and a normal sheet passes.
  - Measure the reviewer's 2.6 MB repro: debug `quark-dev-server`, footprint watchdog, `/usr/bin/time -l`. It must be rejected with low footprint.
- **P2-a:** a lockfile test in `tests/test_ci_supply_chain.py`, as the review describes.
- **P2-b:** cap the `.rels` pre-pass at 4 MiB in total. Measure the reviewer's 3,000-entry repro: it must be rejected in well under 1 s.
- **P2-c:** a constant 32 per `<xf>`, plus a doc line.

**Gate:**
- `docs/loop/gate.sh quick` with the workbook filters;
- `cargo test -p quark-core --locked`;
- the supply-chain pytest.

Clean up your scratch with literal paths only.

**Report** `docs/loop/reports/spl23-b6b-fix1.md`.
