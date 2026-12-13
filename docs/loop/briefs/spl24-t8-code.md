# SPL-24 T8, limit sheet width to 4,096 columns: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R7 and T8;
- ledger rows L105 (Q2) and L115, which are binding;
- `docs/loop/reports/spl24-t8-tests.md`, including its design pins.

**Task:** in `runtime/cache/workbook.rs` `sheet_width`, lower the accepted width from 16,384 to 4,096 columns, as a named constant with a comment citing L105 Q2 and the plan's R7 numbers. A sheet over the limit fails with a 422 whose detail names "4,096" and "columns", reached through `open_failed`. Wrap `WorkbookTooLarge` with context, the way `SheetTextTooLarge` does, so every existing `is::<WorkbookTooLarge>` check keeps working. Make the red tests pass without weakening them. Python is unchanged.

**Gate:** the quick gate line in the tests report, then `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t8-code.md`.
