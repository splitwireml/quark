# SPL-23 batch 2b, import memory: failing tests

Worker `spl23-b2b-tests`. Brief: `docs/loop/briefs/spl23-b2b-tests.md`. Binding: L39, L41, L47. Nothing committed.

## Gate list

```
docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook
```

- `workbook::tests::memory::` matches all 5 tests in the new `runtime/cache/workbook/tests/memory.rs`.
- `workbook_check` and `oversized_workbook` are the existing SEC-3 filters; keep them so the fix doesn't regress batch 2.
- The fix touches `stage_sheet`, so also run `cargo test -p quark-core --lib -- runtime::cache::workbook features::workbooks runtime::sources`. With the new red tests skipped, it gives **69 passed, 0 failed** today.

## Stubs (seams only, behaviour unchanged)

`runtime/cache/workbook.rs`:
- `pub(crate) const CELL_TEXT: u64 = 2 << 30;` sets the N1 budget (L47).
- `stage_sheet` now delegates to a private `stage_sheet_within(conn, path, sheet, table, _cell_text: u64)`, which holds the old body. **Stub:** it ignores the budget.
- `fn sheet_width(first: u32, last: u32) -> Result<usize>` replaces the inline `(last - first + 1) as usize`. **Stub:** it has no cap.

`runtime/cache/workbook_import.rs`:
- `fn import_connection(partial, cache_dir) -> Result<Connection>`: the open plus `configure_spill`, moved out of `build`, which now calls it. **Stub:** it sets no `memory_limit`.

## Tests and red output

All ran in a debug build with `CARGO_INCREMENTAL=0`. RSS is from `/usr/bin/time -l`.

| Test | Today | RSS |
|--|--|--|
| `memory::a_sheet_wider_than_xfd_is_too_large` (`A1` + `XFE1`) | FAIL, `memory.rs:17` "the sheet is over its limit" (staged OK) | **1.73 GB** (red only; see below) |
| `memory::the_width_stops_at_xfd_and_column_xfd_stages` | FAIL, `memory.rs:40` `sheet_width(0, 16_384)` returned Ok | 11 MB |
| `memory::a_column_reference_past_u32_is_rejected_without_a_panic` (`ZZZZZZZ1`, then `ZZZZZZZ2` in a later row) | FAIL, panics in `calamine-0.36.1/src/xlsx/mod.rs:2837:38` (u32 overflow) | 33 MB |
| `memory::cell_text_past_the_budget_is_too_large_and_an_exact_fit_stages` | FAIL, `memory.rs:17`: the budget at `total - 1` still stages | 37 MB |
| `memory::the_cell_text_budget_matches_the_ledger` | pass (pins `CELL_TEXT == 2 GiB`) | 11 MB |
| `workbook_import::tests::the_import_connection_limits_duckdb_memory_to_two_gib` | FAIL: `left: "12.7 GiB"` (DuckDB's default), `right: "2.0 GiB"` | 33 MB |
| `features::workbooks::tests::ole_workbook_upload_is_422_and_leaves_no_node` | **pass**: P2-d is a coverage gap, and the `open_failed` arm already exists | 21 MB |

What the tests pin:
- **Width.** Past `XFD`, staging gives a typed `WorkbookTooLarge` (`error.is::<WorkbookTooLarge>()`, so context wrapping is fine). The test checks `sheet_width` directly at the exact boundary: 16,384 is Ok, 16,385 is rejected. A one-cell `XFD1` sheet stages as column `XFD1`.
- **Overflow.** A seven-letter reference gives `WorkbookTooLarge`, in the first row or a later one, with no panic. calamine panics while it parses `r`, so the fix must reject before calamine reads the reference. The check pass is the likely place. The width cap alone won't do it.
- **N1.** The sheet has no header (its first row is four `1`s), then 10 rows of 4 cells that all point to shared string 0 (`unused`). That makes 4 + 240 = 244 bytes of `cell_text`. A budget of 243 gives `WorkbookTooLarge`, and 244 stages.
- **memory_limit.** The test compares against a fresh connection after `SET memory_limit = '2GiB'`, so DuckDB's display format isn't pinned.
- **OLE.** The 8-byte signature plus a valid workbook gives 422 with the exact detail on both upload routes. No source, stage or upload file is left behind.

## Notes for the code worker and orchestrator

- **Width test cost while red: 1.73 GB.** Before the fix, `A1` + `XFE1` stages 16,385 columns. The heaviest part is DuckDB's appender chunk for a 16k-column table. Once `sheet_width` rejects before `CREATE TABLE`, the test drops to a few MB. Run it alone until then, not alongside the whole suite.
- **An XFD-wide stage costs 1.6 GB.** I measured it: `A1` + `XFD1` through `stage_sheet` alone, debug build, 0.9 s. So no test stages a full 16,384 columns. The exact boundary is pinned on `sheet_width`. That is the per-column cost L39 sends to SPL-24, and it is near L47's 2 GiB target for a valid workbook.
- **Budget scope (open question).** L47 says "per-import", but the seam is per `stage_sheet` call, which means per sheet. A multi-sheet import could stage up to 2 GiB per sheet. If the orchestrator wants one budget across all the sheets of an import, `build` has to pass a running total. My tests don't decide this either way.
- **Header bytes.** The N1 fixture has no header, so the tests don't decide whether header text counts against the budget.
- `features/workbooks/tests.rs` is now exactly 400 lines, the architecture cap. Any further test there needs its own file.

## Files

- New: `crates/quark-core/src/runtime/cache/workbook/tests/memory.rs`.
- Edited: `workbook/tests.rs` (`mod memory;`), `workbook_import/tests.rs` (one test and a helper), `features/workbooks/tests.rs` (one test), and the two stub files above.
- fmt, clippy (`-D warnings`) and the architecture test (11/11) pass.
- Scratch: none written.
