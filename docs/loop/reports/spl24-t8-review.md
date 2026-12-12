# SPL-24 T8 review: 4,096-column sheet limit

Worker: `spl24-t8-review`. Scope: the uncommitted diff under `crates/` (4 files).

**Verdict: ship.** No P1 or P2.

## Checks

1. **Every staging path.** The only call to `sheet_width` is in `stage_sheet_within`, which every staging path reaches: `import_workbook` → `stage_sheet`, called by `mount/workbook.rs::ready_cache`. That function serves node open (`sources.rs:24` → `open_failed`), project mounts (`mount.rs:170`), re-import after eviction (it imports whenever the cache is missing) and `attach_sheet` in joins. Upload and inspect (`stage_workbook` → `sheet_names`) only list sheet names, so they never read width. **Narrow first row, wide later rows:** the width is fixed by the first non-empty row's span. In later rows, `append` keeps only `slot < width` and the loop stops at the first row with no cell in `first_column..=last_column`. A wide later row cannot widen the table, so no sheet wider than 4,096 columns reaches staging. This is the existing design and is unchanged.
2. **Error mapping.** `anyhow::Error::from(WorkbookTooLarge).context(SheetTooWide)` matches `SheetTextTooLarge`'s pattern. `is::<WorkbookTooLarge>()` still matches through the context (asserted in `the_width_stops_at_4096_and_column_xfd_stages`). `open_failed` checks `SheetTooWide` before the generic `WorkbookTooLarge` branch, so the detail is "Sheet exceeds Quark's limit of 4,096 columns". **Frontend:** `lib/api.ts` `responseFor` throws `body.detail`. `App.svelte` `confirmWorkbook` (l.1981) puts `message(reason)` into `error`, so the user sees the detail.
3. **SPL-23 guards** are untouched. `check.rs`, `text.rs`, `rows.rs` and `workbook_import.rs` (`memory_limit = '1GiB'`) have no diff. `an_over_budget_sheet_is_a_422_that_asks_for_csv` passes, and the `SheetTextTooLarge` branch still runs first in `open_failed`.
4. **L116.** The bound is `Duration::from_secs(3)`. The structural checks are both present: `files_under(cache/columnar)` is empty over HTTP, and `duckdb_tables()` = 0 at unit level.
5. **Not vacuous.** In a scratch worktree (HEAD + this diff, `MAX_SHEET_COLUMNS = 16_384`, shared target dir):
   - `the_width_stops_at_4096_and_column_xfd_stages` failed (memory.rs:44).
   - `a_sheet_of_4097_columns_is_a_422_naming_the_limit_before_staging` failed (memory.rs:64).
   - `sparse_sheet_of_4097_columns_is_refused_before_staging` failed with 200 ≠ 422.
   - `sparse_sheet_of_4096_columns_confirms` stayed green.

   The worktree was removed with `git worktree remove` and pruned.

**Gate:** quick gate with the six T8 filters gives `GATE PASSED`. All six filters ran (1 passed each), and fmt, clippy and all 11 architecture checks are green.

## Findings

**P3-1. The detail doesn't name the sheet.** `SheetTextTooLarge` names the sheet ("Sheet “X” takes this import…"), but `SheetTooWide` doesn't. A multi-sheet confirm says "Sheet exceeds…" without saying which sheet.
- Failure scenario: a user picks 5 sheets, one is 5,000 columns wide, and the whole confirm 422s with no pointer to the culprit.
- Fix: add `sheet: String`, as `SheetTextTooLarge` does. `sheet` is in scope in `stage_sheet_within`. This is cosmetic, so it can be deferred.

**P3-2. Wide nodes confirmed before T8 break on re-import.** A node between 4,097 and roughly 8,000 columns that was confirmed earlier now fails when its cache is evicted. Through the node or mount path it gets a clear 422. Through joins (`joins.rs:141-143`) it gets "Invalid filter value: could not read workbook cache": `invalid_value` prints only the outer context, and the wording is pre-existing.
- Failure scenario: a user's existing wide workbook node, after cache eviction, used in a join, shows a misleading message.
- This is the intended product limit (L105 Q2) and rare, because widths near 8,182 already ran out of memory. Note it in the Handoff, alongside the limit. No fix needed in T8.

**P3-3. The message is hard-coded.** "4,096" appears as a literal in the `#[error]` string, apart from `MAX_SHEET_COLUMNS`. If the constant changes and the string doesn't, the message goes stale. The tests pin "4,096", so changing the constant would also need a test edit, which partly guards this. Optional fix: format the message from the constant, as `SheetTextTooLarge` does with `mib = CELL_TEXT >> 20`.
