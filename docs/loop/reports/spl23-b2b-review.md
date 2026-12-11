# SPL-23 batch 2b, import memory: review

Worker `spl23-b2b-review2` (Claude). Brief: `docs/loop/briefs/spl23-b2b-review.md`, with its addendum (L51, L52). Scope: the uncommitted diff outside `docs/loop`, plus `docs/security/threat-model.md`. Read-only. Nothing committed.

**Verdict: `fix`.** There is one P1. The N1 bound doesn't hold at scale. The 2 GiB text budget is charged once per cell, but DuckDB's appender keeps every staged row on its own heap, outside `memory_limit`, and then copies it twice. An 8 KB workbook that the budget accepts peaks at **5.79 GiB footprint and 3.57 GiB RSS**.

## Findings

### P1-1. The cell-text budget doesn't bound memory: the appender holds a sheet's text outside `memory_limit` and copies it twice

**Where.** `workbook.rs` `stage_sheet_within`: one `conn.appender(table)` per sheet, flushed only at the end (`appender.flush()`). There is also an implicit flush on drop.

**Mechanism** (DuckDB sources pinned by duckdb-rs `452fc0b`, `src/main/appender.cpp`):
- `Appender` is built on `Allocator::DefaultAllocator()`, not the buffer manager, so `memory_limit` doesn't cover it.
- Rows collect in `chunk` until 2,048 rows. `FlushChunk` then **copies** them into `collection`. `ShouldFlush` only fires at `DEFAULT_FLUSH_COUNT` = 204,800 rows, because the Rust `Connection::appender` gives no `flush_memory_threshold`.
- So a sheet with fewer than 2,048 rows keeps all of its text in `chunk`. `Flush` then copies it into `collection` and then into `LocalAppend`, which is buffer-managed. That makes about three live copies of up to 2 GiB, on top of the Rust per-row clones.
- **On the reject path too:** the `?` on `WorkbookTooLarge` drops the appender. `duckdb_appender_destroy` then calls `duckdb_appender_close`, which runs `Close`, which flushes. So the near-2 GiB already appended is still copied into the table before the 422 goes out.

**Failure scenario** (debug `quark-dev-server` from this diff, upload then confirm, `/usr/bin/time -l`). I generated the inputs myself with the recheck shape: one shared string of 1 MiB − 64 bytes, an inline header row, and 32 columns of `t="s"` references to it.

| Repro | File | Cell text | Result | Time | Peak RSS | Peak footprint |
|--|--:|--:|--|--:|--:|--:|
| 40 rows × 32 × 1 MiB, shared | 8 KB | 1.25 GiB (under budget) | **200, imported** | 20.3 s | **3.57 GiB** | **5.79 GiB** |
| 80 rows × 32 × 1 MiB, shared | 8 KB | 2.5 GiB | 422 `Workbook is too large to open` | 7.9 s | 1.96 GiB | **6.68 GiB** |
| 80 rows × 32 × 1 MiB, inline strings | 2.7 MB | 2.5 GiB | killed by the 2.5 GiB RSS watchdog, no response | 53 s | 2.59 GiB | 4.02 GiB at kill |

- The 80-row shared case is rejected as the brief requires, but its footprint is 3.3 times the target.
- RSS understates the cost here. The host was swapping (12.6 of 14 GB of swap in use), so pages went to the compressor. L51 makes footprint count.
- The accepted 40-row import also left **2.5 GiB on disk** (cache plus spill) from an 8 KB upload. Per L48 the budget resets for each sheet, so an import of N such sheets writes about N × 2.5 GiB. `max_temp_directory_size` is not set either. This isn't a memory problem, but L48's note that "the memory limit backstops imports of many sheets" doesn't cover disk. Record it for SPL-24, or cap the whole import.

**Fix (suggested).** Bound what the appender holds:
- In `stage_sheet_within`, count the bytes appended since the last flush, and call `appender.flush()` once they pass a small threshold, for example 64 MiB. Flushed rows go into buffer-managed local storage, which `memory_limit` covers and which spills to `duckdb-tmp`.
- Then measure the 40-row and 80-row repros again, by footprint.
- If the peak is still memory_limit plus overhead above 2 GiB, either lower the import `memory_limit` (to 1 GiB, say) or lower `CELL_TEXT` to fit the real amplification. That choice is the orchestrator's.
- Stopping the drop-time flush on the reject path needs the C API's `duckdb_appender_clear`, which duckdb-rs doesn't expose. With periodic flushes, the remainder is at most one threshold, so it stops mattering.

### P2-1. Row numbers still use calamine's unchecked arithmetic: a panic in debug (HTTP 500), a silent wrap in release

`cells.rs` `check_reference` checks only the leading letters. calamine 0.36.1 `get_row_and_optional_column` does `row = row * 10 + digit` without a check (`xlsx/mod.rs:2853`). `get_dimension` subtracts the ends without a check (`:2792`), and `next_cell` does `row_index += 1` (`cells_reader.rs:266`). Results on the debug server, each a 201 upload followed by a confirm:

| Input | Confirm | Panic |
|--|--|--|
| `<c r="A99999999999">` | 500 `Internal error` | `mod.rs:2853` multiply with overflow |
| `<row r="99999999999">` (`<row r>` is never checked) | 500 | `mod.rs:2853` |
| `<dimension ref="A1:A99999999999"/>` | 500 | `mod.rs:2853` |
| `<dimension ref="B2:A1"/>` (end before start) | 500 | `mod.rs:2792` subtract with overflow |
| `<row r="4294967295">…</row><row>…</row>` | 500 | `cells_reader.rs:266` add with overflow |
| 16,385 `<c>` without `r` in one row | 422 (correct: `sheet_width`) | none |

In release these values wrap. I found no memory effect, since the row index only drives the `expected` sequence and the generated names. `workbook.rs`'s own `first.index + 1` and `expected += 1` would also overflow in debug at `u32::MAX`. So the brief's question "checked parsing on every path?" gets a no, for rows.

**Fix.** In the preflight:
- In `check_reference`, also parse the digits with checked arithmetic, and reject a row of 0 or one past Excel's 1,048,576.
- Check `<row r>` in the `Rows` state.
- Reject a `dimension` whose end comes before its start.
- Add one test per row in the table.

### P2-2. The SEC-18 write-up overstates the fix

In `docs/security/threat-model.md`, SEC-18:
- Its heading says "fixed in batch 2b", and the Patch paragraph presents the 2 GiB per-sheet text budget and `memory_limit` as the N1 bound. P1-1 shows the budget allows about 3 GiB of RSS and 6 GiB of footprint, and the appender is outside `memory_limit`. Update it once P1-1 is fixed, or mark SEC-18 as partially fixed.
- It says nothing about row overflow (P2-1), which is a residual of the same class.
- The Tests paragraph has a garbled sentence: "These bounds do not make DuckDB's memory limit a process RSS cap; a cross-batch test preserves column order and inferred types." These are two unrelated claims joined by a semicolon.
- "The watchdog stopped that probe before confirmation completed" is now out of date (see Info 1).
- The other claims hold: the `ZZZZ1` column count, 475,254 columns; the evidence figures of 1.97 GB and 17.5 GB from recheck 2 and 529 MB from recheck 1; the `duckdb-tmp` spill directory; and the 64-column measure batches.

### P2-3 (nit). Numeric cells are formatted twice

`text.rs` `count_cell_text` calls `cell_text` for numbers, dates and errors only to measure them. `append` then formats them again. Over three runs in debug, a 20,000-row by 30-column mixed sheet took **5.86 s at `HEAD` and 6.11 s now, 4.3% slower**. It isn't blocking. An upper bound for numeric text (at most 24 bytes for `%.16g`) would avoid the allocation.

Also a nit: the doc comment on `stage_sheet_within` says "passes `cell_text` bytes", but the parameter is `text_budget`.

## Answers to the brief

1. **N1 scaled:** see P1-1. The 80 × 32 × 1 MiB shared-string sheet is rejected, with RSS under 2 GiB (1.96) but a footprint of 6.68 GiB. The inline variant passes 2.5 GiB of RSS before it is rejected. An under-budget sheet imports at 3.57 GiB RSS and 5.79 GiB footprint. **The bound does not hold.**
2. **Width:** `sheet_width` (checked arithmetic, 1 to 16,384) runs before `names`, `CREATE TABLE`, `declared` and the per-row `values`, so the cap comes first. The preflight checks cell `r` columns and `dimension` columns before calamine parses them, and `expand_empty_elements` covers `<c/>` and `<dimension/>`.
   - **Merged cells and `cols`:** no import path reads them. `worksheet_cells_reader` stops at `</sheetData>`, and nothing calls `merged_regions` or `worksheet_range`. Nothing to cap.
   - **Cells without `r`:** these advance one column at a time, and `sheet_width` rejects them (422, as measured).
   - **Checked parsing:** covers every column path, but not rows (P2-1).
3. **`memory_limit`:** set on the same connection that `build` uses for staging, measuring and the CTAS. `temp_directory` is `cache_dir/duckdb-tmp`, which is asserted by a test and observed (spill under the run's cache directory). It does not govern the appender (P1-1).
4. **Charging before cloning:** yes. `count_cell_text` runs before `value.clone()`. A cell that overflows the budget is never cloned, and lookahead is charged only once. One charge stands for at least four copies, though (P1-1).
5. **SEC-18:** see P2-2.
6. **Speed, debug, three runs each, `HEAD` against this diff:**

| Workbook | `HEAD` confirm (s) | Diff confirm (s) | `HEAD` RSS / footprint | Diff RSS / footprint |
|--|--|--|--|--|
| 20,000 × 30 (one batch) | 5.81, 5.92, 5.86 | 6.15, 6.09, 6.09 (+4.3%) | 0.18 / 0.12 GiB | 0.18 / 0.12 GiB |
| 5,000 × 100 (two batches) | 5.21, 5.05, 5.12 | 5.22, 5.18, 5.16 (+1%) | 0.98 / 0.91 GiB | **0.46 / 0.40 GiB** |

**Addendum, the 64-column batches.**
- **Order:** `chunks(64)` in order, then `extend`. The indices inside a batch are `at * 5 + k` against that batch's own `SELECT`. That's correct at 64, 65 and 128 columns. `typed_measures_keep_column_order_across_batches` covers 70 columns, with types and values.
- **Cost:** a normal sheet of 64 columns or fewer runs the same single scan. At 100 columns it takes 1% longer and uses half the memory.
- **Info 1, maximum width:** a 16,384-column sheet with a string header and a numeric row (every column `TRY_CAST … AS DOUBLE` in the final CTAS) **completes with 200 in 18.6 s, at 2.55 GiB RSS and 1.92 GiB footprint**. That closes the code report's `UNKNOWN`. The peak is proportional to width, and the CTAS shows no optimizer blow-up. Within L52; not reopened.

## Gates (run by me, after all measurements)

```
docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook the_import_connection_spills_under_the_cache_directory typed_measures_keep_column_order_across_batches
```
Result: `== GATE PASSED`.
- fmt and clippy passed; architecture 11/11.
- memory:: 7; memory_limit 1; ole 1; workbook_check 26; oversized_workbook 3; spills 1; across_batches 1.

`cargo test -p quark-core --locked`: exit 0, **551 passed, 0 failed, 17 ignored**.

## Notes and cleanup

- **Shared target directory.** To get a `HEAD` binary, I built a `git archive HEAD` copy into the shared `target/`. Workspace crates get the same metadata hash and relative dep-info, so cargo then took `HEAD`'s quark-core to be fresh for this worktree.
  - I ran `cargo clean -p quark-core`, which freed 4.1 GiB of build output and touched no source, and rebuilt.
  - The dev-server binary's SHA matches the copy I took before the `HEAD` build (`8f2f5603…`), and both gates ran on the rebuilt diff.
  - **Process:** build `HEAD` in a separate target directory, or don't share it.
- Repro generators, inputs, servers and run directories are in my scratchpad. They are deleted after this report.
- No repo files changed except this report.
