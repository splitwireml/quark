# SPL-24 T8 code: 4,096-column sheet limit

Worker: `spl24-t8-code`.

Status: implementation complete; final quick gate PASS and serial core suite PASS. Default parallel-suite timing failures are recorded below.

## Change

- `crates/quark-core/src/runtime/cache/workbook.rs`: `MAX_SHEET_COLUMNS = 4_096`, with L105 Q2 and plan R7's measured memory/time figures. `sheet_width` still measures the first non-empty row's span, before creating the stage table. A narrow span near XFD remains valid.
- `SheetTooWide` is typed context over `WorkbookTooLarge`, following `SheetTextTooLarge`, so existing `is::<WorkbookTooLarge>()` checks keep matching.
- `crates/quark-core/src/runtime/state.rs`: `open_failed` maps that context to 422 with detail `Sheet exceeds Quark's limit of 4,096 columns`. Other workbook error handling stays intact. Imports and documentation keep this file within its 250-line architecture cap.
- Per explicit orchestrator authorization and ledger L116, changed only the HTTP refusal test's timing bound from 1 s to 3 s in `wide_sheet_confirm.rs`; its no-cache-file assertion is unchanged. No other tester-owned assertions changed. Python is unchanged.

## Validation

All cargo invocations used rustup first on PATH and `CARGO_INCREMENTAL=0`. No release builds, commits, agents, or Python changes.

Quick gate command:

```sh
docs/loop/gate.sh quick the_width_stops_at_4096_and_column_xfd_stages a_sheet_of_4097_columns_is_a_422_naming_the_limit_before_staging a_sheet_wider_than_xfd_is_too_large sparse_sheet_of_4096_columns_confirms sparse_sheet_of_4097_columns_is_refused_before_staging an_over_budget_sheet_is_a_422_that_asks_for_csv
```

- PASS before L116: fmt, workspace clippy, all 11 architecture checks, all six requested filters. The HTTP refusal filter completed in 0.02 s; its status, detail, elapsed-time and no-cache-file checks passed.
- Initial development gate failed architecture because `state.rs` was 253 lines; corrected to 250 without moving responsibilities. One hc retry ended unexpectedly with SIGHUP; a subsequent hc run was deliberately stopped to follow the orchestrator's instruction to use the worker shell. The successful quick gate ran in that shell.
- Default `cargo test -p quark-core --locked`, first run: FAIL solely on the HTTP refusal's old 1 s bound (1.541845792 s), alongside the successful 4,096-column confirm. The status/detail assertions had passed. All 570 active library tests passed, along with preceding integration groups. This prompted L116.
- Default full-suite retry: FAIL on pre-existing `features::charts::tests::metric_formula_over_stable_columns_is_cached`, reporting 72.483 ms vs 91.091 ms; 569 library tests passed, 1 failed, 1 ignored. That test is unchanged, per L116.
- Serial full suite (`RUST_TEST_THREADS=1 cargo test -p quark-core --locked`): PASS, exit 0. Library: 570 passed, 1 ignored; all integration binaries and doc-tests passed. Both HTTP width tests passed (binary total 1.82 s). This run compiled before the authorized 1 s to 3 s edit and therefore exercises the stricter refusal bound.
- Final quick gate after L116: PASS, exit 0 (`GATE PASSED`), including fmt, workspace clippy, all 11 architecture checks and all six requested filters on the final files.
- `git diff --check`: PASS.

## Limits

The default parallel full-suite attempts had timing failures as recorded above. Ignored performance tests, Python, frontend, and live-app checks are outside this brief's gates. This is a product width limit; L105 requires it in the eventual Handoff for Ali.
