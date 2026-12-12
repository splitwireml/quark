# SPL-20 tests (spl20-tests)

Stubs (no logic): `sheet_fits(_rows: u64) -> bool { true }` in `crates/quark-core/src/features/exports/xlsx.rs`; `sheet_fits(rows) -> bool: return True` in `backend/app.py`.

Tests (all fail now, for the intended reason):
- Rust `xlsx/tests.rs`: `sheet_fits_holds_at_the_excel_limit_and_not_past_it`, `rows_are_counted_before_any_cell_is_written`.
- Python / shared `tests/test_backend.py` (runs on both backends): `test_sheet_fits_holds_at_the_excel_limit_and_not_past_it` (Python helper only, no Rust counterpart; add it to `tests/rust_pending.txt` if the Rust-mode run complains), `test_xlsx_over_the_row_limit_is_422_fast_and_leaves_no_file`.

Count-first proof: the first cell is a 40,000-char text over 1,048,576 rows. Streaming hits "Excel cell text exceeds 32767 characters"; counting first gives the row-limit message. The shared test also bounds the time (<10 s) and checks no `.export-*` file is left. Existing `too_many_rows_is_422_and_leaves_no_file` in Rust is unchanged.

Gate list:
- `docs/loop/gate.sh quick sheet_fits rows_are_counted`
- `uv run pytest -q tests/test_backend.py -k "sheet_fits or row_limit"`
- `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py -k row_limit` (needs the dev-server binary rebuilt after the code step)
