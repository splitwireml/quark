# SPL-20 review (spl20-review)

**Verdict: ship.** No P0 or P1. Three P2s below, all optional.

Scope: the uncommitted diff outside `docs/loop` (`backend/app.py`, `exports/xlsx.rs`, `exports/xlsx/tests.rs`, `tests/test_backend.py`), checked against L77 and the tests and code reports.

## Gate

- `docs/loop/gate.sh quick sheet_fits rows_are_counted`: **GATE PASSED**. It ran fmt, clippy and the architecture tests, plus `sheet_fits_holds_at_the_excel_limit_and_not_past_it`, `rows_are_counted_before_any_cell_is_written` and `all_sheet_rows_are_counted_before_the_first_sheet_is_written`.
- `uv run pytest -q tests/test_backend.py -k "sheet_fits or row_limit"`: 3 passed.
- `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py -k row_limit`: 2 passed. The dev-server binary (06:13) was newer than `xlsx.rs` (06:12).

## The checks

1. **Boundary: correct in both backends.** The limit counts data rows only: 1,048,575 data rows plus the header is Excel's 1,048,576-row sheet. In Rust, `sheet_fits` is `rows <= 1_048_575`. The streaming backstop starts at `row_number = 1` (row 0 is the header) and rejects only when `row_number > 1_048_575`, so the last data row it accepts is zero-based row 1,048,575, which is Excel's last row. Python's `sheet_fits` is the same `<= 1_048_575`.
2. **Counting first.** Every sheet is counted before any file or workbook exists. In Rust, the count loop comes before `ExportFile::create`. In Python, it comes before `Workbook(...)`; only the empty `NamedTemporaryFile` exists by then, and the existing `except` deletes it. Multi-sheet exports are covered by the later-sheet test in both backends. Both backends count the same inner SQL they export: Rust exports `SELECT cols FROM (<sql>)` and counts `SELECT count(*) FROM (<sql>)`; Python exports `<sql>` and counts `SELECT count(*) FROM (<sql>)`. `ORDER BY` and `LIMIT` inside the subquery count correctly; I checked `ORDER BY v LIMIT 1`, which counts 1. A non-deterministic query can count differently from what it streams; see P2-2.
   **Cost, measured** with DuckDB in Python on a 1M-row, 4-column CSV:

   | Query | `count(*)` | Writing the XLSX (openpyxl) |
   |---|---|---|
   | CSV scan | 0.050 s | 19.2 s |
   | CSV with `ORDER BY` | 0.055 s | n/a |
   | CSV self-join | 0.110 s | n/a |

   For a normal View the count costs under 1% of the export, because DuckDB prunes the projection and the sort. It costs a whole second run only for Views whose work survives `count(*)`: a heavy `GROUP BY`, `DISTINCT` or window over a large source. Over-limit exports get much faster: they fail in milliseconds, where they used to stream about 1M rows first.
3. **Parity: holds.** Both backends return 422 with the same detail, `XLSX holds at most 1,048,575 rows per sheet; filter the View or export it as CSV, Parquet or JSON`, and the shared test asserts the full string on both. Neither leaves a file: Rust never creates one, and Rust's unit tests check `exports_in`. Python deletes its empty temporary file through the outer `except Exception`. A count that fails with a DuckDB error becomes the existing 422 `Invalid SQL query`, and the file is deleted.
4. **Cancellation: the note is accurate.** The count runs through `read_to_end(engine, …)`, which is `Engine::read(None, …)`, so it registers no interrupt, like the rest of the export (`routes.rs` writes to completion by design). The count adds no new kind of hang: a query that never finishes already hung the stream. A slow query now runs twice before the response. That matters only for heavy aggregate Views (item 2). In Python it is worse, because `export` is `@serialized` and holds the app-wide lock for both runs. I accept it: the extra cost is bounded by the query itself, and an export already holds that lock for the much longer XLSX write.
5. **Tests: not vacuous, with one gap.** Mutating `sheet_fits` to `<` fails the helper test at `1_048_575` in both backends. Mutating it to `<= 1_048_576`, or swapping in `>=`, fails at `1_048_576`. Removing the count loop fails `rows_are_counted…` and the later-sheet tests: they would report the text-length error instead. That proof is sound, because an oversized first cell can't reach the row limit unless the rows were counted first. The gap: mutating the Rust **backstop** from `row_number > EXCEL_ROW_LIMIT` to `>=` survives every test (P2-1). I checked these mutations by reasoning, not by running them; the review is read-only.

## Findings

**P2-1: the Rust backstop is untested, and a `>`→`>=` mutation survives.** `xlsx.rs:123` keeps its own comparison, `row_number > EXCEL_ROW_LIMIT`. Since the preflight now rejects every over-limit sheet first, no test reaches the backstop: even `too_many_rows_is_422_and_leaves_no_file` now stops at the preflight. *Failure scenario:* a later edit changes it to `>=`. A sheet of exactly 1,048,575 rows passes the count and is then rejected with 422 partway through the write, and every test still passes. *Fix:* write the check as `if !sheet_fits(u64::from(row_number)) {…}` so that the boundary test pins both paths. That is a one-line change.

**P2-2: Python has no streaming backstop, so a non-deterministic query can still produce a broken workbook.** Rust keeps its streaming guard; Python trusts the count. *Failure scenario:* an export of `SELECT * FROM range(2097152) WHERE random() < 0.5` counts about 1,048,5xx rows, so it fits about half the time, and then streams a different number. When the stream runs past 1,048,575, openpyxl writes the extra rows and returns 200 with a workbook Excel calls corrupt, which is the pre-SPL-20 bug in a rare case. Data changing between the count and the stream does the same. *Fix (optional):* in the XLSX loop, count the rows written and raise the same 422 when `not sheet_fits(written)`. That is about three lines. Or record in the ledger that this case is accepted.

**P2-3: on the Rust backend, the shared test's "no file left" check is vacuous.** `test_xlsx_over_the_row_limit_is_422_fast_and_leaves_no_file` and `test_xlsx_later_sheet_row_limit_is_checked_before_writing` assert `not list(tmp_path.glob(".export-*"))`. The Rust server writes exports to `--cache-dir/exports`, which is `tmp_path/.quark-cache/exports`, so that top-level glob can never match on Rust. The same pre-existing pattern is at `test_backend.py:280`. Rust's own unit tests do check `exports_in`, so nothing is uncovered today. *Fix:* use `tmp_path.rglob(".export-*")`.

**Note, not a finding: Python behaviour now matches Rust on a trailing `;` or `--` comment.** Python used to export `SELECT 1;` and `SELECT 1 -- note` to XLSX, because it ran them unwrapped. The wrapped count now fails them with 422 `Invalid SQL query`. Rust already rejected both: its prepare step `describe`s `(<sql>)`. Python's preview, `query_response`, also wraps them, so a View like that never got as far as an export. CSV, Parquet and JSON are unchanged.
