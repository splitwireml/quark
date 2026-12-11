# SPL-23 batch 2b, fix round 1

Worker `spl23-b2b-fix1` (Claude). Brief: `docs/loop/briefs/spl23-b2b-fix1.md`. Binding: L53. Nothing committed.

**Verdict: P2-1 and P2-2 are fixed. P1-1 is implemented as ruled, but the target is missed.** The flush works: DuckDB's own accounting drops to about 85 MiB after staging. But the process footprint is about 4× the staged text, outside DuckDB's buffer manager, and neither the flush nor a 1 GiB `memory_limit` changes that much. Both N1 repros still pass 2.5 GiB. To land under 2.5 GiB, `CELL_TEXT` would have to drop to about 320 MiB. That decision is the orchestrator's (L53).

## P1-1: periodic appender flush

- `workbook.rs`: the new `FLUSH_TEXT = 64 MiB` constant. `stage_sheet_within` now takes `flush_text`, adds up each appended row's text bytes, and calls `appender.flush()` once they reach `flush_text`. It returns `(columns, flushes)`, which is the test seam. `stage_sheet` passes `CELL_TEXT, FLUSH_TEXT`.
- Test: `memory::staging_flushes_the_appender_each_time_its_text_passes_the_threshold`.
  - It uses the 10-row repeated-string sheet (244 bytes) with a 48-byte threshold. That gives exactly 5 flushes, and all 11 rows are staged.
  - With a 245-byte threshold, there are 0 flushes.
  - It also pins `FLUSH_TEXT == 64 << 20`.
  - Red without the flush: `left: 0, right: 5`.
- Per L53 the target was missed, so `workbook_import.rs` now sets `memory_limit` to **1 GiB**.
  - The test is renamed `the_import_connection_limits_duckdb_memory_to_one_gib` and asserts 1 GiB. That tightens it, per the ruling.
  - The gate filter `the_import_connection_limits_duckdb_memory` still matches it.

### Measurements

The setup:
- Debug `quark-dev-server` from this tree, `/usr/bin/time -l`, upload and then confirm on `/api/nodes/upload`.
- A watchdog polled `footprint -p` every 0.2 s and killed the server above 2.5 GiB of footprint.
- The inputs follow the review's shape: one shared string of 1 MiB − 64 bytes, an inline 32-column header, and N rows of 32 `t="s"` references to it.
- Temporary phase markers (now removed) show where each run was when it ended.

| Repro (text staged) | `memory_limit` | Result | Time | Peak RSS | Peak footprint | Phase reached |
|--|--|--|--:|--:|--:|--|
| 40 rows (1.25 GiB) | 2 GiB | watchdog kill, no response | 3.2 s | 2.70 GB | **3.04 GB** | staging |
| 80 rows (2.5 GiB) | 2 GiB | watchdog kill, no response | 1.9 s | 2.85 GB | **3.04 GB** | staging |
| 40 rows (1.25 GiB) | 1 GiB | watchdog kill, no response | 12.9 s | 2.42 GB | **2.69 GB** | staging |
| 80 rows (2.5 GiB) | 1 GiB | watchdog kill, no response | 23.0 s | 2.31 GB | **2.77 GB** | staging |
| 16 rows (512 MiB) | 1 GiB | watchdog kill, no response | 5.2 s | 2.19 GB | **2.80 GB** | measure query |
| 10 rows (320 MiB) | 2 GiB | 200, imported | 2.7 s | 2.00 GB | **1.97 GB** | done |
| 10 rows (320 MiB) | 1 GiB | 200, imported | — | 1.96 GB | **1.93 GB** | done |
| 8 rows (256 MiB) | 1 GiB | 200, imported | — | 1.44 GB | **1.41 GB** | done |

Footprint at a watchdog kill is the last sample above 2.5 GiB, so the true peak may have been higher. The 80-row sheet never reaches its 422: the watchdog stops staging before 2 GiB of text has been charged.

Why the flush doesn't help: a staging-only probe (a temporary ignored test, now removed), with `memory_limit` at 1 GiB on a file database.

| Sheet (320 MiB of text) | Flush | Peak footprint | `duckdb_memory()` after staging | Footprint after staging / after close |
|--|--|--:|--|--|
| 10 × 32 × 1 MiB | 64 MiB | 1.26 GB | `BASE_TABLE` 0.5 MiB | — |
| 10 × 32 × 1 MiB | none | 1.26 GB | `OVERFLOW_STRINGS` 320 MiB | — |
| 320 × 32 × 32 KiB | 64 MiB | 1.37 GB | 84 MiB in all | 1015 MB / **925 MB** |
| 320 × 32 × 32 KiB | none | 1.23 GB | 321 MiB in all | 1105 MB / **1108 MB** |
| 40 × 32 × 1 MiB | every row | ≥ 2.80 GB (killed at 41 s) | — | — |

What the probes show:
- **The Rust side is small.** The same 320 MiB sheet read through `Rows` and `cell_text`, with no DuckDB, peaks at **41 MB**.
- **It isn't specific to large strings.** Cells of 32 KiB, within Excel's limit, amplify the same way as 1 MiB cells.
- **The memory is held, not a brief spike.** About 1 GB of footprint stays after staging, and it stays after the connection closes, while DuckDB tracks under 85 MiB. It is heap outside DuckDB's buffer manager: either the macOS allocator keeping freed memory, or DuckDB allocations it doesn't count. I didn't go further.
- **The query phases add their own peak.** The measure query (TRIM, TRY_CAST and regexp over whole vectors of long strings) took the 512 MiB sheet past 2.5 GiB after staging had finished.

**Options for the orchestrator:**
- **(a) Lower `CELL_TEXT` to about 256–320 MiB.** Measured: 256 MiB imports at 1.41 GB and 320 MiB at 1.93 GB.
- **(b) Keep 2 GiB and accept the residual for SPL-24.**

Since `memory_limit` barely matters (1.97 → 1.93 GB at 320 MiB), 1 GiB costs nothing. I kept it as L53 rules.

## P2-1: checked row parsing

`cells.rs`:
- `check_reference` now returns the 1-based `(column, row)`. Both parts are parsed with checked arithmetic through a small `number` helper. It rejects a column past `XFD`, a row of 0, and a row past 1,048,576.
- The preflight now also checks `<row r>` in the `Rows` state, with the same function.
- It rejects a `dimension` whose end column or end row comes before its start.

One test per row of the review's table. Each one is red without the fix, at the review's exact panic site:

| Test | Red panic |
|--|--|
| `a_cell_row_past_u32_is_rejected_without_a_panic` | `mod.rs:2853` |
| `a_row_element_past_u32_is_rejected_without_a_panic` | `mod.rs:2853` |
| `a_dimension_row_past_u32_is_rejected_without_a_panic` | `mod.rs:2853` |
| `a_dimension_ending_before_its_start_is_rejected_without_a_panic` (`B2:A1`, `B1:A2`, `A2:B1`, with `A1:B1` still staging) | `mod.rs:2792` |
| `a_row_index_at_u32_max_is_rejected_before_the_next_row` | `cells_reader.rs:266` |
| `rows_stop_at_excel_s_last_row_and_row_zero_is_rejected` (`A0`, `<row r="0">`, 1,048,577 in `<row>` and in a cell; `A1048576` stages) | assertion |

The review's 16,385-cells-without-`r` row was already a correct 422, so it needed no new test.

## P2-2: SEC-18

`docs/security/threat-model.md` SEC-18:
- The heading now says "partially fixed in batch 2b".
- The Patch section now covers the row checks, the flush and the 1 GiB limit.
- A new **Residual (open)** paragraph gives the measured amplification, the figures above, and the disk use with no `max_temp_directory_size`.
- The garbled Tests sentence is split, and the paragraph lists the new tests.
- The stale "watchdog stopped that probe" line is replaced with the review's Info 1 result: 200 in 18.6 s, 2.55 GiB RSS, 1.92 GiB footprint.
- The doc-comment nit on `stage_sheet_within` is fixed as well.

## P2-3: not done

It isn't a one-liner. An upper bound for numeric text would change the bytes charged, and `cell_text_past_the_budget_is_too_large_and_an_exact_fit_stages` pins exact counts for numeric cells. Left for SPL-24 (L53).

## Gates

```
docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook the_import_connection_spills_under_the_cache_directory typed_measures_keep_column_order_across_batches
```
**`== GATE PASSED`.**
- fmt, clippy and architecture (11/11) passed.
- `memory::` 14, `memory_limit` 1, `ole` 1, `workbook_check` 26, `oversized_workbook` 3, `spills` 1, `across_batches` 1.

`cargo test -p quark-core --locked`: **558 passed, 0 failed, 17 ignored.** That is 551 plus the 7 new tests.

## Notes

- **Disk incident.** Watchdog-killed servers and probes left about 14 GB in my scratchpad and filled the disk to 702 MiB free for a few minutes. Two runs failed on it:
  - one with `No space left on device` on the WAL checkpoint;
  - one with a DuckDB `INTERNAL Error: MarkBlockAsModified`, which I take to be fallout from the failed write.

  Both imported cleanly once rerun after cleanup. Other workers running in that window may have seen ENOSPC. Later probes deleted their data directory after each run.
- Files changed: `workbook.rs`, `workbook/cells.rs`, `workbook/tests/memory.rs`, `workbook_import.rs`, `workbook_import/tests.rs`, `docs/security/threat-model.md`, and this report. The probe tests and phase markers were removed. The scratchpad is empty, and no servers are left running.
