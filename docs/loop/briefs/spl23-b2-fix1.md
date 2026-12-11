# SPL-23 batch 2: fix round 1

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b2-review.md` (findings and reproductions) and ledger row L39, which is binding.

Fix the following, each with a regression test that fails before your fix:
- **P0:** budget by a positive basename list, normalized as calamine does (`utils.rs`: `\` to `/`, ASCII lowercase), in any folder. Add the reviewer's `_rels/.rels` relocation case as a test, and confirm the test fails on the current code before you fix it.
- **P1:**
  - Add a worksheet scan in the same pass that rejects any text or tag run over 1 MiB. Tests: a 2 MiB data cell is rejected, and a normal workbook passes.
  - Cap header names at 255 bytes in `header_names`, falling back to the column letter. Test it.
- **P2-a:** media and embeddings are no longer inflated. Test: a workbook with a large `xl/media` part passes.
- **P2-b:** open the file once and seek back for calamine.
- **P2-c:** map `WorkbookTooLarge` to 422 in `open_node_engine`. Test it.

Keep the tests fast: inject small budgets and caps where you can, and don't commit multi-MiB fixtures; generate them in the test.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`, plus your new filters;
- `cargo test -p quark-core --locked`.

Disk is tight (L37): no release builds.

**Report** `docs/loop/reports/spl23-b2-fix1.md`.
