# SPL-23 batch 2b, import memory: fix round 3

Worker `spl23-b2b-fix3` (Claude). Brief: `docs/loop/briefs/spl23-b2b-fix3.md`. Binding: L55. Nothing committed.

| Finding | Status |
|--|--|
| N1 (P1), the per-sheet budget lets a many-sheet workbook pass 2.5 GiB | **fixed**: one budget for the whole import; 8-sheet repro measured at 1.32 GiB |
| N2 (P2), a duplicate `r` on `<c>` gets past the row preflight | **fixed**: duplicated attributes on `<c>`, `<row>` and `dimension` are refused |
| P2-2 / N3, SEC-18 out of date | **fixed** |
| N4 (nit), the 422 doesn't name the sheet and hardcodes "256 MiB" | **fixed** along with N1 |

## N1: one budget for each import (L55)

- `workbook_import.rs` `build` takes `cell_text: u64` and passes `&mut cell_text` to every `stage_sheet` call. `import_workbook` passes `CELL_TEXT`.
- `stage_sheet` and `stage_sheet_within` take `text_left: &mut u64`. `Rows` starts from it, and staging writes what is left back into it when the sheet ends.
- `SheetTextTooLarge` is now `{ sheet: String }`. `Rows` passes the sheet name to `count_cell_text`. The MiB figure comes from `CELL_TEXT >> 20` (N4). `open_failed` uses `downcast_ref` and answers with the error's own text.
- The new 422:
  > Sheet “S2” takes this import past the cell text Quark can import from a workbook (256 MiB). Save it as CSV and import that instead.
- **Test:** `workbook_import::tests::budget::the_cell_text_budget_spans_every_sheet_of_one_import`.
  - Two sheets of 8 bytes each. Each one alone builds under a 12-byte budget; both together are rejected.
  - The 422 names “Two” and keeps "Save it as CSV".
  - It failed before the fix (`build` had no budget). It also fails when I put back a per-sheet reset (`&mut { cell_text }` in `build`): the panic is at `expect_err`. I reverted that afterwards.
- `an_over_budget_sheet_is_a_422_that_asks_for_csv` now checks for “Sheet1” in the message, instead of comparing it with the old unit struct's text.

### Measurement (recheck 1's repro)

- Debug `target/debug/quark-dev-server`, built from this tree.
- `/usr/bin/time -l`, a fresh data directory for each run, and a watchdog that polled `footprint -p -f bytes` every 0.2 s, set to kill above 2,684,354,560 bytes.
- Input, the same shape as recheck 1:
  - one shared string of 1 MiB − 64 bytes;
  - a 32-column inline header;
  - 8 rows of 32 shared references for each sheet, so 256 MiB − 16 KiB of text for each sheet.
- Upload went to `/api/nodes/upload`, then every sheet was confirmed on `/api/nodes/upload/{id}/confirm`.

| Sheets | File | Confirm | Confirm time | Peak RSS | Peak footprint | Disk after |
|--:|--:|--|--:|--:|--:|--:|
| 1 | 3.3 KB | **200** | 3.3 s | 1.31 GiB (1,411,514,368 B) | **1.32 GiB** (1,416,545,960 B) | 745 MiB |
| 8 | 10.5 KB | **422**, names “S2” | 2.6 s | 1.34 GiB (1,439,907,840 B) | **1.32 GiB** (1,420,428,968 B) | 12 KB |

- The watchdog never fired.
- The 8-sheet run went from 2.88 GiB (killed) under recheck 1 to 1.32 GiB, the same as one sheet just under the budget.
- A rejected import leaves only the data directory's scaffolding. The upload is deleted, as `catalog.rs` documents.

## N2: duplicated attributes are refused

- `cells.rs` has a new `attribute(tag, name)` helper. It iterates `tag.attributes()` with quick-xml's duplicate check on, so `AttrError::Duplicated` propagates. It returns the matching attribute.
- It replaces `try_get_attribute`, which runs `with_checks(false)` and stops at the first match, for `<c r>`, `<row r>` and `dimension ref`.
- calamine's `get_attrs!` matches raw keys exactly, so `x:r` is not `r` to either reader.
- The error is not `WorkbookTooLarge`, so `open_failed` answers 400 `Could not open source: … duplicated attribute …`. That fits a malformed file. The orchestrator can rule if 422 is preferred.
- **Test:** `workbook::tests::memory::a_duplicate_cell_reference_is_rejected_without_a_panic`, with `<c r="A2" r="A99999999999">` on row 2.
  - Before the fix it panicked at `calamine-0.36.1/src/xlsx/mod.rs:2853:38`.
  - Now it errors with "duplicated attribute".

## P2-2: SEC-18

`docs/security/threat-model.md` SEC-18:
- **Evidence:** adds recheck 1 and this report.
- **Patch:**
  - The preflight checks the `r` of `<c>` and `<row>` and the `ref` of `dimension`, and refuses duplicated attributes.
  - The budget is for the whole import (L55, reversing L48), and the 422 names the sheet.
- **Residual:**
  - Replaces the "inferred, not re-measured" line with measured figures:
    - 1.32 GiB for one sheet just under the budget;
    - 0.98 GiB for single-sheet rejections (recheck 1);
    - 1.32 GiB for the 8-sheet rejection, against 2.88 GiB with per-sheet budgets.
  - Disk: about 745 MB of cache for an import just under the budget, now a cap for every import.
  - Adds the SPL-24 watch item from L55.
- **Tests:** adds the duplicated-`r` test and the multi-sheet import test.

## Other changes

- The test-file cap (400 lines, `architecture`) forced two moves:
  - The N1 test lives in a new `workbook_import/tests/budget.rs` (`mod budget;` in `workbook_import/tests.rs`).
  - The tests stage single sheets with `whole_budget()`, a three-line helper in `workbook/fixtures.rs`. Taking `&mut CELL_TEXT` directly triggers rustc's `const_item_mutation` warning.
- The other test edits only pass the new budget argument. No assertion was weakened.

## Gates

`docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook the_cell_text_budget_spans` → **`== GATE PASSED`**. fmt, clippy and architecture all passed.

`CARGO_INCREMENTAL=0 cargo test -p quark-core --locked`: **561 passed, 0 failed, 17 ignored**. That is recheck 1's 559 plus the two new tests.
- Lib: 512.
- Second unittest target: 4.
- Integration tests:

| Target | Passed |
|--|--|
| architecture | 11 |
| cache_property | 2 |
| cancellation | 4 |
| dev_server | 2 |
| engine_version | 1 |
| odd_names | 2 |
| read_pool | 5 |
| sort_collations | 2 |
| sort_positions | 2 |
| sort_sql_relations | 2 |
| sort_stats | 2 |
| sort_ties | 5 |
| time_zones | 5 |
| perf_acceptance | 17 ignored |

## Cleanup

- The scratch generator, the harness, the inputs and the logs are deleted.
- Each run's data directory was deleted after its run.
- No server is left running.
