# SPL-23 batch 2b, fix round 2: report

Worker `spl23-b2b-fix2`. Brief: `docs/loop/briefs/spl23-b2b-fix2.md`. Binding: L54. Nothing committed.

**Verdict: done, gates green.** `CELL_TEXT` is 256 MiB. An over-budget sheet gets a 422 that says to save it as CSV. SEC-18 matches the new budget.

## Changes

- **`runtime/cache/workbook.rs`:** `CELL_TEXT` is `256 << 20` (was `2 << 30`). The doc comment cites L54. The `SheetTextTooLarge` re-export is added.
- **`runtime/cache/workbook/text.rs`:** new `SheetTextTooLarge` (`pub(crate)`). Its message is "This sheet has more cell text than Quark can import from a workbook (256 MiB). Save it as CSV and import that instead." `count_cell_text` is the one cell-text budget site (only `Rows` calls it). On overflow it returns `WorkbookTooLarge` wrapped in `SheetTextTooLarge` via `anyhow` context. That keeps `is::<WorkbookTooLarge>()` true, so the existing budget checks and tests still match. The type lives in `text.rs` because `check.rs` hit the 250-line architecture cap (254 lines) when it was there.
- **`runtime/state.rs`:** `open_failed` checks `SheetTextTooLarge` first. It answers 422 with that message. Every other `WorkbookTooLarge` still gets "Workbook is too large to open", so the SEC-3 inflation and width paths are unchanged.
- **`runtime/cache/workbook/tests/memory.rs`:**
  - `the_cell_text_budget_matches_the_ledger` now pins `256 << 20`. That is the only changed assertion. No test was weakened or removed.
  - New `an_over_budget_sheet_is_a_422_that_asks_for_csv`. It stages the exact-fit fixture one byte over budget. It checks the error is `WorkbookTooLarge`, then checks `open_failed` gives 422 with the `SheetTextTooLarge` text, which contains "256 MiB" and "Save it as CSV".
- **`docs/security/threat-model.md`, SEC-18:**
  - The patch bullet now says 256 MiB per sheet (`CELL_TEXT`, L54) and that overflow is a 422 telling the user to save as CSV.
  - The residual paragraph states the budget as 256 MiB. It keeps the measured 1.41 GB footprint at 256 MiB and 1.93 GB at 320 MiB, and drops the open "orchestrator's call" wording.
  - The tests paragraph lists the 256 MiB value and the 422 advice.
  - SEC-3's 256 MiB is the inflation budget for shared strings, not the cell-text budget, so it stays as is.

## Gates

- `docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook`: **GATE PASSED** (fmt, clippy, architecture 11/11, all filters). The new `an_over_budget_sheet_is_a_422_that_asks_for_csv` ran and passed.
- `CARGO_INCREMENTAL=0 cargo test -p quark-core --locked` (full): **all green**. Lib 510 passed, 0 failed. Every integration target passed too.
- Fmt: a first gate run failed on fmt in my two edited files, so I ran rustfmt on them. A second run failed the 250-line architecture cap on `check.rs`, so I moved the type to `text.rs`. The final run passed.

## Notes and open points

- **Product wording.** The 422 text is the brief's example, adjusted to "This sheet has more cell text than Quark can import from a workbook (256 MiB). Save it as CSV and import that instead." It matches the existing plain tone ("Workbook is too large to open", "...aren't supported"). Ali still needs to sign off on the wording and the limit (L54 flagged it).
- **Not re-measured.** The review's 40-row and 80-row repros now hit the 256 MiB budget and should be rejected near the 256 MiB footprint (1.41 GB measured). I didn't re-run those scratch repros, so SEC-18 says "inferred", not measured.
- **Unchanged on purpose:** the 1 GiB `memory_limit`, the 64 MiB flush, and the SEC-3 inflation budgets.
- **Scratch files:** I wrote logs to `$TMPDIR` and deleted them. Nothing else was written outside the repo.
