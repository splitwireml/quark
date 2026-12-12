# SPL-20 fix round 1 (spl20-fix1)

PASS. All three P2s fixed (L78).

- **P2-1** `xlsx.rs`: the streaming backstop now calls `past_the_limit(row_number)` (`!sheet_fits(..)`). New test `the_streaming_backstop_accepts_the_last_excel_row_and_rejects_the_next`. Mutation-checked: `sheet_fits` `<=`→`<`, and the backstop as `>=`, both fail it.
- **P2-2** `backend/app.py`: XLSX loop counts rows written and raises the same 422 (`XLSX_ROW_LIMIT_MESSAGE`, shared with the preflight) when `not sheet_fits(written)`. The existing `except` deletes the temp file. Test `test_xlsx_stream_past_the_limit_is_422_and_leaves_no_file` (python_only; seam: patched `sheet_fits` passes the preflight, then fails the stream). Mutation-checked: removing the backstop fails it.
- **P2-3** `tests/test_backend.py`: every `.export-*` no-file assert now uses `tmp_path.rglob`, including the old one in the oversized-cell test. Rust writes under `.quark-cache/exports`, so it is no longer vacuous. Not mutation-run on Rust (no easy seam); verified by path reasoning.

## Validation
- PASS `docs/loop/gate.sh quick sheet_fits rows_are_counted the_streaming_backstop`
- PASS `uv run pytest -q tests/test_backend.py -k "sheet_fits or row_limit or stream_past or oversized or non_read_only"`: 6 passed
- PASS `QUARK_TEST_BACKEND=rust ... -k "row_limit or stream_past or oversized"`: 3 passed, 1 skipped (python_only), dev server rebuilt first
- PASS `git diff --check`

## Changed files
`crates/quark-core/src/features/exports/xlsx.rs`, `crates/quark-core/src/features/exports/xlsx/tests.rs`, `backend/app.py`, `tests/test_backend.py`, this report.
