# SPL-23 batch 2: recheck round 4 (narrow)

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b2-recheck3.md`, run as a fresh instance. Read it, then ledger row L44 and `docs/loop/reports/spl23-b2-fix5.md`.

1. Rerun the P1-d polyglot probe, keeping peak memory under 2 GiB.
2. Try to get around the OLE rejection: a leading prefix before the OLE header, a zip with OLE inside, an OLE stream named in the rels.
3. Check that P2-c catches the `<f>`-swallows-`</c>` mutation at 1,536 cases.
4. Look at the diff since recheck 3 for anything else.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`;
- `cargo test -p quark-core --locked` (full).

Keep it to about 30 minutes.

**Report** `docs/loop/reports/spl23-b2-recheck4.md`: findings, and a verdict: `ship` or `fix`.
