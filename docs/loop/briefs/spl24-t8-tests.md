# SPL-24 T8, limit sheet width to 4,096 columns: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R7 and T8;
- ledger rows L105 (Q2: a 422 above 4,096 columns, before staging) and L115, which are binding;
- the SPL-23 import limits already in place: the width cap, the cell-text budget, and `memory_limit`. Find where the width is checked today (`workbook/check.rs` or the import path), and what the current cap and its message are.

**Task:** write T8's red tests; change no production logic.
- A one-row sheet of 4,097 columns gets a 422 whose message names the 4,096-column limit, in under 1 s, before staging. Prove "before staging" with no cache file or stage table created, or with timing.
- 4,096 columns confirm with a 200. T5's `wide_sheet_confirm` may already cover this; reuse it, don't duplicate it.
- The limit applies on every path that stages a sheet: preview or inspect, if it reads widths, and confirm.
- Python: say what `backend/app.py` does at these widths. Don't change Python; L105 accepts that Rust refuses where Python is slow.

**Gate list:** the exact cargo commands.

**Report** `docs/loop/reports/spl24-t8-tests.md`.
