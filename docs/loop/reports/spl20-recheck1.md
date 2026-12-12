# SPL-20 recheck round 1 (spl20-recheck1)

**Verdict: ship.** All three P2s from `spl20-review.md` are fixed, and the mutations below confirm it. I found nothing new at P0, P1 or P2.

## Gate
- `docs/loop/gate.sh quick`: **GATE PASSED**. So did `quick sheet_fits rows_are_counted the_streaming_backstop`.
- `uv run pytest -q tests/test_backend.py -k "sheet_fits or row_limit or stream_past or oversized or non_read_only"`: 6 passed.
- `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py -k "row_limit or stream_past or oversized or non_read_only"`: 4 passed, 1 skipped (the `python_only` stream test). I rebuilt the dev server from the current source first.

## Findings checked (mutations run, then the source restored and checked with `cmp`)
| Finding | Mutation | Result |
|---|---|---|
| P2-1 | Rust `sheet_fits` `<=`→`<` | Fails both `sheet_fits_holds…` and `the_streaming_backstop…` |
| P2-1 | Rust backstop as `u64::from(row_number) >= LIMIT` | Fails `the_streaming_backstop…` at 1,048,575. **Fixed** |
| P2-2 | Python `sheet_fits` `<=`→`<` | Fails `test_sheet_fits…` |
| P2-2 | Python stream backstop disabled (`if False:`) | Fails `test_xlsx_stream_past_the_limit…`. **Fixed** |
| P2-3 | Python: remove `path.unlink` from the outer `except Exception` | Fails 4 tests, including both row-limit no-file tests |
| P2-3 | Rust: leak an `.export-*.xlsx` (`mem::forget(ExportFile::create(..))`) and rebuild the dev server | Fails 3 shared tests on Rust (oversized, over-limit, later-sheet). **Fixed**: `rglob` now reaches `.quark-cache/exports` |

## Diff since the review
- Python: the backstop sits in the inner `try`. The raised `HTTPException` runs the worksheet cleanup, then the outer `except Exception` deletes the temp file and re-raises with its detail intact, because it is not a `duckdb.Error`. It checks before `append`, so the 1,048,576th data row is rejected, and that row matches the Rust boundary. The per-row check costs very little next to openpyxl's `append`.
- `XLSX_ROW_LIMIT_MESSAGE` in Python and `row_limit_exceeded()` in Rust each keep the message in one place. The shared tests assert the full string, so the two cannot drift apart.
- The monkeypatch seam works: `export` looks up the module-global `sheet_fits` when it runs.
- Observation, not a finding: an inline rewrite of the Rust *preflight* condition, bypassing `sheet_fits`, would go uncaught, because no test runs a sheet of exactly 1,048,575 rows. Both checks call the pinned helper, so this is accepted.
