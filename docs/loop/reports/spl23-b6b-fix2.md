# SPL-23 b6b fix round 2 (worker spl23-b6b-fix2)

**N1b is fixed.** `parse` in `check.rs` refuses any element name longer than `MAX_NAME` (1 KiB). The check covers `Start`, `Empty` and `End`, and it fails with `WorkbookTooLarge` (ledger L73). With `MAX_DEPTH` (1,000), quick-xml's open-tag stack is bounded at about 1 MiB.

## Change

- **`check.rs`:** adds `pub(super) const MAX_NAME: usize = 1 << 10`, with a doc line. The `parse` match now measures `tag.name()` for `Start`, `Empty` and `End`, and fails when `depth > MAX_DEPTH || name_len > MAX_NAME`.
- **`tests/versions.rs`:** adds a `with_part` helper, which streams one part into a copy of a fixture zip, and two tests.

## Tests (both failed before the fix)

To check that they failed, I set the cap to `usize::MAX` for one run, then put it back.

| Test | What it pins | Before the fix |
|--|--|--|
| `workbook_check_rejects_nested_tags_with_long_names` | 990 nested tags in a sheet, each named 1 MiB − 64 B. The deflated upload is under 8 MiB. `check_workbook` refuses it. | Failed. The check passed, with about 1 GiB RSS. |
| `workbook_check_caps_element_names_at_one_kib` | In a sheet and in `theme1.xml`, names of 100 bytes and of exactly 1,024 bytes pass, and 1,025 is refused. `sheet_names` refuses the theme case too. | Failed on the 1,025 case. |

The first test takes about 17 s in debug, almost all of it deflating 1 GiB to build the input.

## Live probe

- **Server:** debug `quark-dev-server`, rebuilt from this tree, with fresh data and cache directories.
- **Requests:** upload, then confirm.
- **Measurement:** `/usr/bin/time -l`, and a `footprint` watchdog every 0.2 s with a kill limit of 2.5 GiB. The watchdog never fired.

| Probe | Upload | Confirm | Peak footprint |
|--|--|--|--|
| **Recheck's repro:** 990 nested tags named 1 MiB − 64 B, closed. Inside them, 255 cells reference one shared string of 1 MiB − 64 B. The upload is 2,031,106 B. | 201 | **422** in 0.05 s | 13.5 MB (3.06 GiB, killed, before) |
| **Control:** the same shape with 100-byte names nested 50 deep, and a short string | 201 | 200 | 15.3 MB |

## Attribute keys and values: no unbounded path

- **quick-xml 0.42 `Reader`:** calamine's `XlReader` is a plain `quick_xml::Reader`, not an `NsReader`, so it keeps no stack of namespace bindings.
  - The only state that lasts across events is `opened_buffer` (names, now bounded) and `opened_starts` (one `usize` per depth, bounded by `MAX_DEPTH`).
  - Attributes are parsed lazily from the event buffer, which is cleared every event and capped at 1 MiB by `Runs`.
- **calamine 0.39:** what it keeps between events is:
  - shared strings, styles and formats, which are already budgeted;
  - sheet names and defined names, from `workbook.xml`, which is capped by `WORKBOOK`;
  - per-sheet `formulas` and `array_formulas`.
  - The formula maps fill only in `next_cell_with_formula*` and `next_formula`. Quark reads cells with `next_cell` (`rows.rs`), so they stay empty.
  - Nothing keeps attributes across nesting.

So there was nothing to bound.

## Gate

- **`docs/loop/gate.sh quick workbook xlsx`:** GATE PASSED, exit 0.
  - Architecture: 11 passed.
  - `workbook`: 93 passed (91 before, plus the 2 new tests).
  - `xlsx`: 8 + 1 passed.
- **`cargo test -p quark-core --locked`:** exit 0, with 591 passed, 0 failed and 17 ignored.

## Files

- `crates/quark-core/src/runtime/cache/workbook/check.rs`
- `crates/quark-core/src/runtime/cache/workbook/tests/versions.rs`

I deleted my scratch files (generators, inputs, server directories and logs).
