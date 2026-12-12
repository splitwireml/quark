# SPL-23 batch 6b: recheck round 2

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path, never a variable.

You are the same reviewer role as `docs/loop/reports/spl23-b6b-recheck1.md`, run as a fresh instance. Read it, then ledger row L73 and `docs/loop/reports/spl23-b6b-fix2.md`.

1. Rerun N1b with the footprint watchdog.
2. Try every variant on the remaining byte budget of the open-tag stack: names just under 1 KiB × 999 depth, namespace prefixes, very long attribute keys or values on nested elements, many attributes, and entity references in names.
   - Anything that peaks above 2.5 GiB of footprint is a P1.
   - Confirm the fix-2 claim that no attribute path grows without bound.
3. Check the fix-2 diff for anything new.

**Gate:**
- `docs/loop/gate.sh quick` with the workbook filters;
- `cargo test -p quark-core --locked`.

Keep it to about 20 minutes.

**Report** `docs/loop/reports/spl23-b6b-recheck2.md`: a verdict, `ship` or `fix`.
