# SPL-24 T6 review: CSV encoder rewrite

Worker `spl24-t6-review`. Read-only on product code. Scope: the uncommitted diff outside `docs/loop`, plus the untracked tests.

**Verdict: `ship`.** There is no P1. The encoder writes the same bytes as before on everything I tried. One P2 is a test gap, not a bug: the guard that prefixes formulas after removing illegal characters has no test. It is a cheap fix, and I recommend making it before the commit.

## Gate
1. `docs/loop/gate.sh quick csv_`: **PASS**. Fmt, clippy (`-D warnings`), architecture and the CSV tests.
2. `cargo build -p quark-core --bin quark-dev-server --locked && QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py`: **31 passed**. I ran it after a forced rebuild of the main checkout's dev server, confirmed by a `Compiling quark-core` line, because my scratch mutants had overwritten `target/debug/quark-dev-server`. The binary in place now is built from the real diff.

## Check 1: byte identity beyond the 31 cases
I used a scratch worktree at HEAD with the diff applied. A temporary test file held the **old encoder verbatim from HEAD**: `csv_text`, `csv_line`, `timedelta_text`, `write_time`, the old `python_float_repr` and the old header path. It compared that encoder with the new buffered path. **Zero byte differences.**
- **Arrow text, through `append_csv_array`, compared with `export_cell` + old `csv_text` + old `csv_line`.** 300 random batches, 6,189 rows, 1 to 3 columns. The columns mix `Utf8`, `LargeUtf8` and `Utf8View`, with type names VARCHAR, JSON, UUID and `TIME WITH TIME ZONE`, so both the borrowed fast path and the slow path ran.
  - The alphabet covers comma, quote, CR, LF, NUL, BEL, BS, VT, FF, U+000E, U+001F, TAB, `= + - @`, space, apostrophe, é, 日, 😀, 𝄞, U+FFFE, U+FFFF, U+FFFD, DEL, NEL, U+2028 and ZWSP.
  - The strings include NULL, empty strings, fields made only of illegal characters, and 70k+ character strings longer than the 64 KiB buffer.
  - Each batch also checks a random header through the old header path, which stripped illegal characters before `csv_text`.
- **Scalar cells, through `append_csv_field` with single true and false, compared with old `csv_line(old csv_text)`, and also through `csv_text` and `python_float_repr`.** 2,474,757 cells:
  - 2M random f64 bit patterns and 200k scaled integers.
  - ±2,000 ULPs around 1e16, 1e-4, 1e-5, 1e15, 1e17, 1e-3, MIN_POSITIVE, MAX and 1.0.
  - Mantissas of 1, 1.5, 9.999999999999999, 5 and 2.2250738585072014 at every exponent from -330 to 309.
  - Subnormals, ±0.0 and ±MAX.
  - NaN, -NaN and ±inf through `python_float_repr`.
  - 100k durations, including ±1 day ±1 µs, `i64::MAX` and `i64::MIN+1` µs, plus 100k ints.
  - The NaiveDate and NaiveDateTime MIN and MAX, times with sub-micro nanos, decimals and bools.
  - The output is written after existing text in the buffer (`prev,e1,`), so appending to a used buffer is checked too.
- **DuckDB end to end.** 200,000 random rows of DOUBLE (exponents ±320), REAL, BIGINT, VARCHAR (random special and illegal characters, `''` and NULL), INTERVAL, TIMESTAMP (±1,585 years) and `DOUBLE[]`. Each row is compared as the whole 7-column line and as each column alone, which tests the single-column rule.
- **Reasoning check.** The fast path matches `string_json` exactly, including the TIMETZ exclusion (`shared/encode/scalar.rs:134`). Quoting is decided before stripping, which is sound because `, " \r \n` are never illegal XML. The quoting rule for days ≠ 0 is the same as the old "contains a comma" test, because only a timedelta with days ≠ 0 contains a comma. `header.len() == columns.len()`, since both come from the same SQL's DESCRIBE, so `single` is unchanged.

## Check 2: shared callers
`csv_text` and `python_float_repr` produce the same bytes as before over every input above. Each caller is listed by file and line.
- `python_float_repr`:
  - `shared/literal.rs:45` (`literal()`, SQL literals for JSON numbers, used by `relation/builder.rs`).
  - `shared/encode/cell.rs:183` (`float_key`, map keys in `cell_json`/`python_str`, which pages and the charts in `charts/{line,scatter,groups}.rs` use).
  - `shared/encode/export/nested.rs:92` (floats nested in list, struct and map text for the CSV, XLSX and JSON exports).
- `csv_text`: `nested.rs:100` (nested Bool, Int, Decimal, Date, Time and Duration in every export format).
- Unchanged: `iso_text`, `export_cell`/`plain_cell` (XLSX `xlsx.rs:18`) and `is_illegal_xml` (`xlsx.rs:119`, `names.rs:50`).
- `write_python_float_repr` and `append_csv_*` have no caller outside the CSV path.
- **Unchanged output for every caller.**

## Check 3: errors and resources
- `write_all` and `flush` still go through `map_err(write_failed)?`, and `for_each_batch` errors still propagate with `?`, so a failed write, a cancellation or a DuckDB error comes back the same way. The `ExportFile` guard in `service.rs` is untouched: on `Err`, the closure's `BufWriter` drops first, where its best-effort flush ignores errors as before, and then the guard deletes the file.
- The larger 1 MiB buffer changes only how much a failed export may flush into a file that is then deleted.
- `buffer.clear()` runs at the start of every row, after the header has been written, and an error returns before the next row. So no row's bytes can leak into the next one. The scratch run also checked appending after existing text.
- **No issue.**

## Check 4: CI coverage
**Yes.** In `ci.yml`, the `core` job on macOS, Windows and Ubuntu runs `cargo test -p quark-core --locked`. That builds the package's bin targets, so `target/debug/quark-dev-server` is fresh. It then runs `uv run pytest -q` with `QUARK_TEST_BACKEND: rust` (`ci.yml:54-56`), the path `backend_client.py:34` launches. The file is `rust_only`, so the Python-only job at `ci.yml:178` skips it. Nothing needs adding. As the tests report notes, CI covers TIMESTAMPTZ and TIMETZ in UTC only.

## Check 5: do the tests have teeth (scratch mutants, worktree removed)
| Mutant | Crate unit tests (`csv_`, `float`) | Parity pytest | Scratch differential |
|---|---|---|---|
| M1: drop `'\r'` from `write_text_field`'s quote set | **green** | red (`text`) | red |
| M2: `magnitude >= 1e16` changed to `> 1e16` | red (`csv_float…`, `float_repr_matches_python`, `csv_text_formats…`, `nested_floats…`) | red (`double`, `list_double`, `mixed_row`) | red |
| M3: formula check on the raw first character, not the first legal one | **green** | **green** | red |
| M4: single-field quoting `all(is_illegal_xml)` changed to `is_empty()` | **green** | **green** | red |

M1 and M2 show that the kept tests have teeth for the quoting and float rules. M3 and M4 survive, which gives the findings below.

## Findings

### P2-1: the formula prefix after an illegal character is untested (CSV-injection guard)
- **File:** `shared/encode/export/csv.rs:146-153`.
- **Failure scenario:** a refactor checks the formula prefix on the raw text, as in mutant M3. A cell `chr(0) || '=HYPERLINK(...)'` is then exported as `=HYPERLINK(...)` without its leading `'`, because the NUL is stripped after the check. That re-opens formula injection in spreadsheet apps. Both kept suites stay green under M3.
- **Fix:** add rows to the parity `text` case, such as `(chr(0) || '=1+1'), (chr(7) || '-x'), (chr(65534) || '@x')`. They compare against Python's own bytes, so they also confirm that Python strips first. A crate unit test alongside would catch it without a dev-server rebuild.

### P3-1: a single-column field of only illegal characters is untested
- **File:** `csv.rs:141-142`.
- **Failure scenario:** mutant M4 survives. In a one-column export, a cell made only of illegal characters, such as `chr(0)`, would then be written as an empty line `\r\n`, not `""`. Python writes `""`, and the line would read back as a blank row.
- **Fix:** add `(chr(0))` to the parity `single_empty` case.

### P3-2: the crate's unit tests don't cover quoting in the new path
- **File:** `tests/buffered.rs`.
- **Failure scenario:** mutant M1 is caught only by the parity pytest, which needs a rebuilt dev server. A local `cargo test` stays green.
- **Fix:** add a few text-only cells to `buffered.rs`, compared with `csv_line`: lone CR, lone LF, a lone `"`, and an illegal character followed by `=`. That also covers P2-1 in `cargo test`.

### P3-3: the day computation is duplicated
- **File:** `csv.rs` `append_csv_field`, the arm for `Duration` with days ≠ 0.
- **Failure scenario:** the arm repeats `num_microseconds().unwrap_or_default().div_euclid(86_400_000_000)` from `write_timedelta`. If one changes, for example to Python's 30-day month or a clamp, without the other, the quotes and the comma inside the field disagree and the row splits into an extra column.
- **Fix:** share a `fn whole_days(delta) -> i64`, or a module-level `DAY` constant.

### P3-4: `csv_line` has no production caller now
- **File:** `export.rs:219`.
- **Failure scenario:** it is kept only as the test oracle in `buffered.rs`, so it will drift silently if someone edits it thinking it is live.
- **Fix:** add a one-line doc comment saying it is the oracle, or move it under `#[cfg(test)]`.

## Disk
The scratch worktree was removed with `git worktree remove --force`, and the scratch files were deleted. 15 GiB is free. No perf build was run.
