# SPL-24 T5, two-phase workbook measure with 16-column batches: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R6, R7 and T5;
- ledger rows L104, L105 and L110, which are binding;
- `docs/loop/reports/spl24-t5-tests.md`.

**Task:** in `runtime/cache/workbook_import.rs` (`measure`, `column_expression`):
- **Phase 1:** measure `filled`, the numeric ratio and `has_fraction` for every column, in batches of at most 16 columns.
- **Phase 2:** measure the DATE and TIMESTAMP ratios and `has_time` only for columns whose numeric ratio is below 0.9 and that aren't declared as dates, again in batches of at most 16.

Name the batch size as a constant, with a comment on why 16 (binding cost grows with the square of the batch; plan R7). Make the red tests pass without weakening them.

The type rules must not change: they follow Python's `_xlsx_table` order (`backend/app.py` about 470–505), and the guards pin them. Python itself is unchanged.

**Gate:**
- the quick gate line and the whole-binary command in the tests report;
- the perf command in the tests report. Build once, keep at least 8 GiB free, and delete `target/perf` afterwards;
- `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t5-code.md`, with the before and after perf figures, and peak RSS for the 4,096-column sheet if you can get it cheaply.
