# SPL-23 batch 2: fix round 2

Worker: `spl23-b2-fix2`. Inputs: `spl23-b2-recheck1.md` and ledger L41. N1 is not touched (batch 2b).

## P1: one cap for each cell, string and inline string

**Approach.** The check now reads each part with quick-xml 0.41, the parser calamine uses, set up the way calamine's `xml_reader` sets it up: `check_end_names = false`, no trimming, `check_comments = false`, `expand_empty_elements = true`. So the check sees the same elements calamine sees.

- The existing byte scanner (`Runs`) still sees every byte first, through a `Tee` reader. So quick-xml never buffers an event longer than the cap, plus one 8 KiB `BufReader` fill. `Tee` also does the counting and the `kept` copy that `scan` did before.
- A new `Cells` tracker (`runs.rs`) counts the bytes of each value against `budget.run`.
- quick-xml is now a direct dependency, pinned `=0.41.0`, which matches calamine's. `Cargo.lock` gains one dependency edge and no new crate.

**What counts.** Inside one `<c>`, `<si>` or `<is>`, it counts every text, CDATA, entity, comment and processing-instruction byte, escaped. Comments, PIs and `<r>` runs don't reset the count.

- It also counts tags inside an open `<t>`, and inside `<v>`. calamine's `<t>` loop never clears `text_buf`, so it keeps those raw bytes too.
- It doesn't count rich-text formatting outside `<t>` (`<rPr>` and its children). calamine clears that buffer after each event.
- So the rule is a little stricter than L41's "text and CDATA". The extra parts are comments and PIs in a value, and tags inside `<t>`. Excel writes neither.

**Where a count ends.** Names match the way calamine matches them, and end names are not checked:

| Event | How it matches | Effect |
|--|--|--|
| Start tag | By local name | Opens the element |
| `</t>`, `</v>`, `</si>`, `</is>` | By the exact name of their start tag | Closes that element |
| `</c>` | By local name, only when no `<t>`, `<v>`, `<si>` or `<is>` is open | Closes the cell |

The count resets only when all of these are closed. So an end tag like `</c>`, or a `</t>` under a prefixed `<x:t>`, can't end the count while calamine is still joining text.

**Parse errors.** quick-xml fails on an end tag with nothing left open, even with name checks off. When it fails, calamine fails at the same point, so nothing after that point is joined into a value. In that case the check still inflates and counts the rest of the part, with `Runs` only.

**Tests** (`tests/cells.rs`, new because `budget.rs` would pass the architecture test's 400-line cap):

- `workbook_check_caps_each_cell_however_it_is_split`. Each case below holds 128 KiB in 8 KiB pieces, against the 64 KiB cap in `SMALL`, and each is rejected. The same cases at 32 KiB pass the check, and `stage_sheet` imports each one, joined by calamine, at exactly 32 KiB. So the attacks are real, and the cap is not stricter than calamine.
  - In an inline string, `<t>` split by `<!---->`, by CDATA and by `<?p?>`
  - Rich-text runs
  - A `t="str"` `<v>` split by comments
  - 32 Ki `<x/>` tags inside `<t>`
  - `</c></is></v>` inside `<t>`, balanced
  - `</t>` inside `<x:t>`
  - A rich-text `<si>` in the shared strings
- `workbook_check_accepts_a_cell_exactly_at_the_cap`: a cell exactly at the cap passes, and calamine reads it as one value of the expected length. One byte more fails.
- `workbook_check_does_not_count_rich_text_formatting`: an `<is>` with 4 Ki formatted runs (about 180 KiB of markup, 4 KiB of text) passes.
- The caps are still injected (`SMALL`), so these tests run in about 0.3 s.

## N2: relationship parts are limited to 1 MiB

Any part the check reads whole whose basename ends in `.rels` (`_rels/.rels`, `workbook.xml.rels`) is limited to `RELS = 1 MiB`, under the part and total budgets. So the copy kept of `workbook.xml.rels` is at most 1 MiB plus 1 byte.

Test: `workbook_check_limits_relationships_to_one_mib`. With the real `BUDGET`, both rels parts pass at 512 KiB and fail at 2 MiB, and so does `sheet_names`.

## N3: listing sheet names skips the sheet pass

- `check` takes `with_sheets`, and `open` passes it through.
- `sheet_names` passes false and `stage_sheet` passes true. Every import reopens the file with the full check.

Test: `workbook_check_lists_sheets_without_scanning_them`. A workbook with a 2 MiB cell lists `["Sheet1"]`, and `stage_sheet` on it fails with "Workbook is too large to open".

## Regression proof

I disabled each fix in place: `Cells::see` returned early, `RELS` was `u64::MAX`, and `with_sheets` was forced to true. The four regression tests failed: the split cells, exactly at the cap, rels and sheet names. The other 17 `workbook_check` tests passed. Then I restored the files, and the gate below ran on the restored tree.

## Changed files

- `crates/quark-core/Cargo.toml`, `Cargo.lock`: quick-xml `=0.41.0`.
- `runtime/cache/workbook/runs.rs`: `Cells`.
- `runtime/cache/workbook/check.rs`: `Tee`, `parse`, `RELS`, `with_sheets`, and the doc on `Budget::run`.
- `runtime/cache/workbook.rs`: `open(path, with_sheets)`.
- `runtime/cache/workbook/tests.rs`: `mod cells`.
- `tests/budget.rs`: shared helpers are now `pub(super)`, plus the N2 and N3 tests.
- `tests/cells.rs`: new.

## Gate

- **`docs/loop/gate.sh quick workbook_check oversized_workbook`:** `== GATE PASSED`.
  - fmt, clippy and the architecture test pass.
  - All 21 `workbook_check_*` tests pass.
  - Both `oversized_workbook` tests pass, in 9.9 s.
- **`cargo test -p quark-core --locked`:** 534 passed, 0 failed, 17 ignored. That is the recheck's 529 plus the 5 new tests.

## Open

- I did not measure the cost against the recheck's 50,000-row workbook. The check now parses each sheet with quick-xml as well as scanning its bytes, so import gets a little slower. Staging no longer scans sheets at all (N3).
- N1 is still open, for batch 2b.
