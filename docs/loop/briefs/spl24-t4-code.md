# SPL-24 T4, XLSX zip level 3: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger rows L105 (Q4) and L109, and `docs/loop/reports/spl24-t4-tests.md`.

**Task:** in `features/exports/xlsx.rs`, call `set_zip_compression_level(3)` on the workbook before `save_to_writer`, with a one-line comment citing L105 Q4 (Excel's own level; about 12% larger, much less deflate time). Nothing else. Make the red test pass without weakening it.

**Gate:**
- the quick gate line in the tests report;
- the perf command in the tests report. Build the perf profile once, keep at least 8 GiB free, and delete `target/perf` afterwards.

**Report** `docs/loop/reports/spl24-t4-code.md`, with the before and after perf figures and file sizes.
