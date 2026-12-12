# SPL-24 T5 tests: two-phase workbook measure, 16-column batches

No production logic changed. One test-only visibility change: `perf_acceptance/routes.rs::write_workbook` is now `pub(super)` so the new perf module reuses the spec 9 workbook.

## Files
- `crates/quark-core/src/runtime/cache/workbook_import/tests/two_phase.rs` (new; `mod two_phase;` added to `tests.rs`)
- `crates/quark-core/tests/wide_sheet_confirm.rs` (new integration binary, CI)
- `crates/quark-core/tests/perf_acceptance/workbook_measure.rs` (new; `mod workbook_measure;` + header line in `main.rs`)
- `crates/quark-core/tests/perf_acceptance/routes.rs` (`write_workbook` → `pub(super)`)

## Tests and their state today

| Test | Kind | Today | Why |
|--|--|--|--|
| `two_phase_measure_keeps_every_kinds_type_and_values` | guard | green | numeric, integer, fraction text, date text, timestamp text, declared date, declared date then text, 85/15 mixed, text: types and values per Python `_xlsx_table` rules |
| `two_phase_measure_keeps_types_and_values_across_16_and_64_column_batches` | guard | green | 200 columns cycling number/word/date text/timestamp text; every column's type and first cell |
| `date_and_timestamp_casts_run_only_for_columns_below_numeric_share_and_not_declared_dates` | route | **red** | QueryLog shows `TRY_CAST("numeric" AS DATE)`: every column gets all five measures in one query |
| `measure_batches_hold_at_most_16_columns` | route | **red** | "a measure query holds 64 columns" (`columns.chunks(64)`) |
| `sparse_sheet_of_4096_columns_confirms` (`--test wide_sheet_confirm`) | CI | green, **3.9–4.0 s in debug** | no `#[ignore]` needed |
| `workbook_confirm_with_two_phase_measure_meets_its_cap` | perf, ignored | **red** 1815.7 ms > 1600 | matches plan R6 baseline 1.80 s |
| `sparse_sheet_of_4096_columns_confirms_within_its_cap` | perf, ignored | **red** 3754.9 ms > 2500 | matches plan R7 baseline 3.74 s |

Route tests stage the sheet on an in-memory connection, enable `QueryLog`, call `measure` directly and read `duckdb_logs`. The cast check looks for `"<col>" AS DATE)` / `"<col>" AS TIMESTAMP)` (case-insensitive), so it holds for any SQL shape that quotes through `quote_ident`. It also requires date text, timestamp text, mixed and text columns still get both casts, and the 16-column test checks phase-2 ratios map back to the right columns (non-contiguous subset, 150 of 200).

## Rulings the code worker should know
- "Declared as dates" is tested for `Declared::Date` only (`declared_date`, and `declared_mixed`: a date cell then text, numeric share 0.01, so only the declaration keeps it out of phase 2). `Declared::Timestamp`/`Time` are not asserted either way; skipping them too is harmless, since `column_expression` ignores their ratios.
- `declared_mixed` follows Python: DATE column, NULL for the text rows.
- The CI case lives in its own integration binary because `features/workbooks/tests.rs` is at the 400-line test cap.

## Gate list
- `docs/loop/gate.sh quick workbook_import::tests::two_phase sparse_sheet_of_4096_columns_confirms typed_measures_keep_column_order_across_batches typed_tables_follow_python_rules serial_dates_reinterpret_only_when_declared`
- Whole binary for the CI case: `cargo test -p quark-core --locked --test wide_sheet_confirm`
- Perf (idle, this Mac): `CARGO_INCREMENTAL=0 cargo test -p quark-core --profile perf --test perf_acceptance workbook_measure -- --ignored --nocapture --test-threads=1` (build ≈3 m 50 s, cases 17 s; delete `target/perf` after)

Today the quick gate passes fmt, clippy and architecture and stops at the two red route tests, as expected. `target/perf` and the perf temp dirs are deleted; 16 GiB free.
