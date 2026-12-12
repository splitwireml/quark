# SPL-23 batch 6b: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path, never a variable.

You are the same reviewer role as `docs/loop/reports/spl23-b6b-review.md`, run as a fresh instance. Read it, then ledger rows L71 and L72 and `docs/loop/reports/spl23-b6b-fix1.md`.

1. **N1.** Rerun the nesting repro, and look for variants that get around the depth cap: self-closing tags, CDATA, comments, processing instructions, deep nesting in a whole part rather than a sheet, `Empty` events, and mixed `Start`/`End` names. Use the footprint watchdog.
2. **P2-a, P2-b and P2-c:** rerun the `.rels` repro, read the lockfile test and check the styles bound.
3. Check that real workbooks still import. Generate one with deep-ish but legal nesting, such as rich text runs and `extLst`.
4. Check the fix diff for anything new.

**Gate:**
- `docs/loop/gate.sh quick` with the workbook filters;
- `cargo test -p quark-core --locked`.

Keep it to about 25 minutes.

**Report** `docs/loop/reports/spl23-b6b-recheck1.md`: a verdict, `ship` or `fix`.
