# SPL-24 T8 red tests: sheet width limit of 4,096 columns

## Where the width is checked today
- `crates/quark-core/src/runtime/cache/workbook.rs` `sheet_width` (called in `stage_sheet_within`, after the first non-empty row is read and **before** `CREATE TABLE` of the stage table): accepts 1..=16,384 (Excel's `XFD`, SEC-18, L47), else `WorkbookTooLarge` ("Workbook is too large to open"), which `runtime/state.rs::open_failed` maps to a 422.
- `workbook/cells.rs::check_reference` also refuses raw references past `XFD`; untouched.
- Every path that stages a sheet (confirm, node open, workspace mount, `attach_sheet`) goes `import_workbook` → `build` → `stage_sheet` → `sheet_width`. Upload/inspect (`register_upload`, `sheet_names`) only lists sheet names (`open(path, false)`) and never reads widths, so there is no preview path to cover. A check in `sheet_width` covers all of them.
- Note for the code worker: `import_workbook` creates the partial cache file (`import_connection`) before staging and removes it on failure; "before staging" here means before the stage table, and nothing is left on disk.

## Tests (all red today, for the right reason)
1. `src/runtime/cache/workbook/tests/memory.rs`
   - `the_width_stops_at_4096_and_column_xfd_stages` (renamed from `the_width_stops_at_xfd_and_column_xfd_stages`, tightened 16,384 → 4,096 per L105 Q2; not weakened): `sheet_width(0,4095)` and `(12288,16383)` = 4,096; `(0,4096)`, `(0,16383)`, `(0,16384)` are `WorkbookTooLarge`; a lone `XFD1` cell still stages. Red: `(0,4096)` is Ok(4097) today.
   - `a_sheet_of_4097_columns_is_a_422_naming_the_limit_before_staging`: A1 + `FAO1` through `stage_sheet_within` errors; `open_failed` gives 422 whose detail contains "4,096" and "column"; the connection has zero tables (`duckdb_tables()`); then A1 + `FAN1` stages 4,096 columns. Red: staging succeeds today.
   - Module doc updated to the new limit.
2. `tests/wide_sheet_confirm.rs` (T5's file; shared helper `confirm_sheet_of`, T5's 4,096 test reused through it, stale "64-column batches" comment fixed per L111)
   - `sparse_sheet_of_4096_columns_confirms`: 200 (green, unchanged meaning).
   - `sparse_sheet_of_4097_columns_is_refused_before_staging`: HTTP confirm → 422, `detail` contains "4,096" and "column", confirm under 1 s, and no file under `cache/columnar`. Red: 200 today.

Design pins the code worker must meet: the 422 detail names "4,096" and "column(s)". The error type is free, but it must reach a 422 through `open_failed` (wrapping `WorkbookTooLarge` with a context, like `SheetTextTooLarge`, keeps every other `is::<WorkbookTooLarge>` check working). Width is the first row's span, as today.

## Python (`backend/app.py` `_xlsx_table`)
No width limit. It runs one full `read_xlsx` scan per column to measure ratios, so a 4,097-column sheet does 4,097 full-sheet scans and takes minutes (plan R7). Unchanged; L105 accepts that Rust refuses where Python is slow. Product limit, for the Handoff (L105).

## Gate list
```
docs/loop/gate.sh quick the_width_stops_at_4096_and_column_xfd_stages a_sheet_of_4097_columns_is_a_422_naming_the_limit_before_staging a_sheet_wider_than_xfd_is_too_large sparse_sheet_of_4096_columns_confirms sparse_sheet_of_4097_columns_is_refused_before_staging an_over_budget_sheet_is_a_422_that_asks_for_csv
```
Raw cargo:
```
cargo test -p quark-core --lib -- runtime::cache::workbook::tests::memory
cargo test -p quark-core --test wide_sheet_confirm
```
No other Rust, pytest or frontend test references widths past 4,096 (grepped 16384/16_384/XFD/4097/8182).
