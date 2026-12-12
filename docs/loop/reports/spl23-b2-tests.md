# SPL-23 batch 2, XLSX inflation budget: failing tests

Worker: spl23-b2-tests. Covers SEC-3, with the budgets from ledger L33.

## Stub

In `crates/quark-core/src/runtime/cache/workbook.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget { pub part: u64, pub total: u64 }
pub const BUDGET: Budget = Budget { part: 256 << 20, total: 1 << 30 };   // L33 values, final
pub fn check_workbook(path: &Path, budget: Budget) -> Result<()>        // stub: Ok(())
```

The doc comment states the contract:

- A part other than `xl/worksheets/*` that inflates past `budget.part` fails with "Workbook is too large to open".
- So do those parts together when they pass `budget.total`.
- The check counts the bytes actually inflated, not the sizes the zip declares.

The code worker wires `check_workbook(path, BUDGET)` in before calamine opens the file: in `open`, or in `sheet_names` and `stage_sheet`. Then they map the error to 422 in `stage_workbook` and delete the upload, as the 400 path already does.

## Test support

- **Dependency.** `zip = { version = "=8.6.0", default-features = false, features = ["deflate"] }` is added as a dev-dependency. That is the version and feature set calamine already uses. `Cargo.lock` gains one line, `"zip 8.6.0"` under quark-core, and no new packages. The code worker will need the same entry under `[dependencies]`.
- **Fixture.** `runtime/cache/workbook/fixtures.rs` is `#[cfg(test)] pub(crate)`:
  - `padded_workbook(&[(part, bytes)])` builds a valid one-sheet workbook with `ZipWriter` and deflate. It can pad any part with an XML comment of `A`s, streamed in 1 MiB chunks.
  - `understate_size(bytes, part, n)` rewrites a part's declared uncompressed size in its local header and its central directory entry.
- **File layout.** The new workbook tests are in `runtime/cache/workbook/tests/budget.rs`, declared as `mod budget;` from `tests.rs`. Keeping them in `tests.rs` broke the 400-line test-file cap. `pages/service/tests/*.rs` already uses this layout.

## Tests

Unit tests run against `Budget { part: 1 MiB, total: 1.5 MiB }`:

| Test | Today |
|--|--|
| `workbook_check_budget_matches_the_ledger` (`BUDGET` is 256 MiB / 1 GiB) | passes (constant pinned) |
| `workbook_check_rejects_shared_strings_over_the_part_budget` (2 MiB shared strings; also asserts `sheet_names` reads it as `["Sheet1"]`) | **fails** |
| `workbook_check_rejects_parts_over_the_total_budget` (0.9 MiB shared strings + 0.9 MiB styles) | **fails** |
| `workbook_check_counts_inflated_bytes_not_declared_sizes` (2 MiB shared strings declared as 16 B; asserts only `is_err`) | **fails** |
| `workbook_check_passes_a_normal_workbook` (with the small budget and with `BUDGET`) | passes (guard) |
| `workbook_check_ignores_worksheets_because_they_stream` (4 MiB `sheet1.xml` passes; `stage_sheet` still reads it) | passes (guard) |

The understated-size test asserts only `is_err`. Either a budget error or the zip crate's own size or CRC error is acceptable. Only trusting the declared size fails.

Route test, in `features/workbooks/tests.rs`:

| Test | Today |
|--|--|
| `oversized_workbook_upload_is_422_and_leaves_no_node` | **fails** |

- It uploads a workbook whose shared strings are `BUDGET.part + 1 MiB`, to both `/api/nodes/upload` and `/api/projects/p/sources/upload`.
- It expects `422 {"detail": "Workbook is too large to open"}`.
- No source, no pending stage and no upload file may be left behind.

**Status choice: 422**, as SEC-3's patch names it. Unreadable workbooks keep their existing status, 400 "Could not open source: …".

The route test uses the real budget and takes about 5.8 s in a debug build.

## Failure output

The run used `CARGO_INCREMENTAL=0 cargo test -p quark-core --locked --lib -- workbook_check oversized_workbook`:

```
test runtime::cache::workbook::tests::budget::workbook_check_budget_matches_the_ledger ... ok
test runtime::cache::workbook::tests::budget::workbook_check_passes_a_normal_workbook ... ok
test runtime::cache::workbook::tests::budget::workbook_check_rejects_parts_over_the_total_budget ... FAILED
test runtime::cache::workbook::tests::budget::workbook_check_counts_inflated_bytes_not_declared_sizes ... FAILED
test runtime::cache::workbook::tests::budget::workbook_check_rejects_shared_strings_over_the_part_budget ... FAILED
test runtime::cache::workbook::tests::budget::workbook_check_ignores_worksheets_because_they_stream ... ok
test features::workbooks::tests::oversized_workbook_upload_is_422_and_leaves_no_node ... FAILED

workbook_check_rejects_*: panicked at tests.rs: the workbook is over budget: ()
workbook_check_counts_inflated_bytes_not_declared_sizes: assertion failed: check_workbook(&path, SMALL).is_err()
oversized_workbook_upload_is_422_and_leaves_no_node: assertion `left == right` failed: /api/nodes/upload
  left: (201, {"id": "...", "name": "sheets.xlsx", "kind": "workbook", "sheets": ["Sheet1"]})
 right: (422, {"detail": "Workbook is too large to open"})
test result: FAILED. 3 passed; 4 failed; 0 ignored; 0 measured; 461 filtered out; finished in 5.82s
```

These all pass:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -D warnings`
- the `architecture` test

## Gate list

`docs/loop/gate.sh quick workbook_check oversized_workbook`

## Files

- `crates/quark-core/Cargo.toml` and `Cargo.lock`: the dev-dependency
- `crates/quark-core/src/runtime/cache/workbook.rs`: the stub, and the `fixtures` module declaration
- `crates/quark-core/src/runtime/cache/workbook/fixtures.rs` (new)
- `crates/quark-core/src/runtime/cache/workbook/tests.rs`: `mod budget;`
- `crates/quark-core/src/runtime/cache/workbook/tests/budget.rs` (new)
- `crates/quark-core/src/features/workbooks/tests.rs`: the route test
