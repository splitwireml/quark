# SPL-23 batch 6b, calamine and zip upgrade: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- SEC-3 and SEC-10 in `docs/security/threat-model.md`;
- ledger rows L43, L44, L48, L54, L55, L64 and L67, which are binding;
- `docs/loop/reports/spl23-b6b-tests.md`.

**Task:** make the 4 red tests pass.
1. **The upgrade.**
   - Bump calamine to 0.39 or later, rust_xlsxwriter to 0.105 or later, and zip to 9.0.5 or later.
   - Pin quick-xml with `=` at exactly the version calamine now uses.
   - Read calamine's changelog from 0.36 to the target. List the changes that touch XLSX reading: shared strings, the dimension, cell types, dates, the `Xlsx::new` signature, `worksheet_range` and errors. Adapt our code.
2. **The SEC-3 preflight** (`runtime/cache/workbook/check.rs`, `cells.rs`, `strings.rs`, `runs.rs`, `rows.rs`) must still see exactly what calamine parses.
   - If calamine changed how it locates parts, follows `_rels`, handles inline strings or treats `uniqueCount`, update the check to match, and say what changed.
   - All existing workbook tests stay green **without** changing their assertions. If one has to change, stop and report it.
3. **Ignores:** apply L67 to `.cargo/audit.toml`, and run `cargo audit --deny warnings`.
4. **Exports:** the XLSX writer (rust_xlsxwriter) still produces files that open. Run its tests and the live export test.

**Gate:**
- `docs/loop/gate.sh full`;
- the supply-chain pytest;
- `cargo audit`;
- a timing check: import a 50,000 × 10 workbook before and after, debug build is fine.

Before you finish, list every changed file from `git status --short`.

**Report** `docs/loop/reports/spl23-b6b-code.md`.
