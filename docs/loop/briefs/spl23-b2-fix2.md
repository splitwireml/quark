# SPL-23 batch 2: fix round 2

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b2-recheck1.md` (its reproductions) and ledger row L41, which is binding.

Fix the following, each with a regression test that fails before your fix:
- **P1:** a per-element cap. All text and CDATA inside one `<c>`, `<si>` or `<is>` element counts together against 1 MiB (escaped bytes). Comments, processing instructions and `<r>` runs don't reset the count.
  - Tests: one cell split by `<!---->`, by CDATA, by a processing instruction and by rich-text runs is each rejected when its sum is over the cap. A normal workbook, and a cell just under the cap, pass.
  - Keep the injected caps so the tests stay fast.
- **N2:** a separate 1 MiB limit on `.rels` parts. Test it.
- **N3:** `sheet_names` skips the sheet pass. Test that staging a workbook with an oversized sheet still lists its sheets, while importing that sheet fails.

Don't do N1. It's batch 2b.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`, plus your filters;
- `cargo test -p quark-core --locked` (full).

Disk is tight: no release builds.

**Report** `docs/loop/reports/spl23-b2-fix2.md`.
