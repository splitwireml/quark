# SPL-23 batch 2, fix round 3

Worker: `spl23-b2-fix3`. Inputs: `spl23-b2-recheck2.md`, ledger L42, and calamine 0.36.1's own reader code (`XlsxCellReader::new`, `next_cell`, `read_value`, `read_string_with_bufs`, `read_shared_strings`, `get_attrs!`), plus quick-xml 0.41's `read_to_end!`.

**Result:** P1-a, P1-b and P2-b are fixed. Each has a test that failed before the fix. The quick gate passes, and the full `quark-core` suite passes.

## P1-a: the scan now follows calamine's readers step for step

The old `Cells` followed the shape of the XML. The new one follows calamine's two readers, state by state:

- **`Sheet`** mirrors `XlsxCellReader::new` and `next_cell`:
  - `Head` lasts until `<sheetData>`. `Rows` runs until `</sheetData>`.
  - `Cell(child)`: inside a cell, any start tag opens a child, as in `read_value`.
    - `is` opens a `Text`.
    - `v` and `f` open a `Value`, by exact name.
    - Any other start tag is calamine's "Expecting 'v, f, or is' node" error. calamine reads no further, so the sheet machine goes to `Done`.
  - `</c>` is honoured only when no child is open.
- **`Text`** mirrors `read_string_with_bufs`:
  - It ends at the first end tag with the exact closing name, outside a `<t>`.
  - `<t>` opens a run, unless an `<rPh>` is open. The run ends at the first `</t>` with its exact name.
- **`Shared`** mirrors `read_shared_strings`. `Head` lasts until `<sst>`. After that, only `<si>` opens a `Text`, and `</sst>` ends the part.
- **Both machines run over every part,** each with its own count. A relationship can make any part a sheet, including `sharedStrings.xml`, and the sheet pass skips whole parts.
- **Strings open only where calamine opens them.** A `<si>` or `<is>` outside a cell is now ignored in a sheet, as calamine ignores it.
- **A count restarts only when its machine leaves the cell or the string,** which is when calamine's does.
- **Fail closed:** a start tag with the same exact name inside an open `<f>` or `<v>` is rejected as "too large".
  - Here calamine's two ways of ending (the first end tag, or `read_to_end_into`'s depth count) could disagree, depending on `t`.
  - With that rejected, both ways end at the first end tag of the same name, so `t` doesn't matter.
  - No real writer nests these.

**Files.** `runs.rs` went over the 250-line architecture cap, so I split it by responsibility:

- `runs.rs` keeps `Runs`, the event bounds.
- New `cells.rs`: `Cells`, `Sheet` and `Child`.
- New `strings.rs`: `Shared`, `Text` and the `uniqueCount` check.
- `check.rs` changed only to pass `Budget` into `scan` and `parse`.

### Tests, in `tests/cells.rs`

- **`workbook_check_stays_in_step_with_calamine_through_formulas_and_stray_strings`:**
  - The four recheck probes (`desync_f`, `_si`, `_is` and `_d`), at 128 KiB against `SMALL`.
  - Two more probes, which I found by mutating the new code (see below): two `</c>` inside an `<f>`, and `</is>` inside a phonetic `<t>`.
  - Each case first asserts that calamine really joins the whole 128 KiB `<v>`, then that the check rejects it.
- **`workbook_check_never_passes_a_value_calamine_joins_past_the_cap`:** the differential test.
  - The generator is a seeded xorshift, with no new dependency. It makes 384 cases of 128 KiB in 8 KiB text events. One case in three puts the soup in `sharedStrings.xml`, behind 64 `t="s"` references.
  - Each case is random cells with random children (`<f>`, `<v>`, `<x:v>`, `<is>`, `<is><t>`). Stray markup goes between and inside them: `<c…>`, `</c>`, `<f>`, `<v>`, `<is>`, `<si>`, `<t>`, `<r>`, `<rPh>`, their end tags, and comments.
  - Why it is structured: pure random soup stops calamine almost at once, at the first child that is not `<f>`, `<v>` or `<is>`. With pure soup, no case joined a value over the cap.
  - calamine runs on every case, without the check. Whenever the check accepts a case, every value calamine returned must be at most the cap.
  - Two floors keep the test meaningful. At least 4 cases must have calamine joining past the cap (7 do now). At least 16 cases must be accepted.

### Red before the fix

| Test | Failure on the old code |
|--|--|
| probes | `<f> swallowing </c>`: check returned `Ok` |
| differential | `case 186: calamine joined 90112 bytes from <is><c t="str"><x:v>AAAA…` |

### Mutations of the new code

| Mutation | Caught by |
|--|--|
| `<f>` treated as an unknown child (`Done`) | probes and differential |
| `<is>` opens a string between cells | probes and differential |
| `</c>` closes an open `<f>` or `<v>` | first survived; now the "two `</c>`" probe |
| phonetic flag ignored | first survived; now the "phonetic `<t>`" probe |

The tree was restored byte for byte after each run (checked with `cmp`).

## P1-b: `uniqueCount` is bounded by the part budget

- **The fix.** On calamine's `<sst>`, every `uniqueCount="…"` (or `'…'`) in the raw attributes must be empty, or plain digits of at most `budget.part / 5`. Anything else is rejected, including overflow, a sign, or any other character. This runs inside the same `Shared` machine, before calamine would call `reserve`.
- **The test.** `workbook_check_rejects_more_unique_strings_than_the_part_could_hold`, in `tests/budget.rs`:
  - The 1.5 KB repro shape (`288230376151711744`), against `BUDGET`.
  - `SMALL.part / 5` passes. One more fails, in double and in single quotes. A 23-digit value fails, and so does `+5`.
  - calamine is never called, so the test cannot abort the process.
- **Red before the fix:** `the workbook is over budget: ()`, meaning the check accepted it.

## P2-b: version pins

- **The pin.** `crates/quark-core/Cargo.toml` now has `calamine = "=0.36.1"`, with a comment pointing to L42. `Cargo.lock` is unchanged by this, and `--locked` passes.
- **The test.** `workbook_check_parses_with_the_quick_xml_calamine_uses`, in the new `tests/versions.rs`:
  - It asserts that calamine is pinned exactly.
  - It asserts that in `Cargo.lock`, calamine and quark-core each depend on exactly one quick-xml, the version of the direct `=` pin (0.41.0).
  - The lock also holds a quick-xml 0.42.0 from another workspace package, not from quark-core's tree. So the test checks the version each of the two packages resolves to, not how many quick-xml versions the whole lock holds.
- **Red before the fix:** `calamine is pinned exactly`.

## Gate

- **`docs/loop/gate.sh quick workbook_check oversized_workbook`:** exit 0, `== GATE PASSED`.
  - fmt, clippy and the architecture tests pass.
  - 25 `workbook_check_*` tests pass, and both `oversized_workbook_*` tests pass.
  - My new tests carry the `workbook_check` prefix, so this filter already runs them.
- **`cargo test -p quark-core --locked`:** exit 0. Across 17 test binaries: **538 passed, 0 failed, 17 ignored.** That is fix2's 534 plus my 4.
  - The first full run hit `No space left on device`: the disk had 157 MiB free. Three tests failed on it, mine among them.
  - I deleted `target/debug/incremental`, which is only a build cache, and reran with `CARGO_INCREMENTAL=0`. Everything passed.
  - **The disk is still about 680 MiB from full.** `target/debug/deps` is 21 GB. That needs a call from you before the next full gate.

No release builds were run, and nothing was committed.

## For the orchestrator

1. **New, not fixed (outside this round): `<definedName>` in `workbook.xml`.**
   - `read_workbook` (calamine `xlsx/mod.rs:523-538`) joins every text and entity of a `<definedName name="…">` until the end tag with its exact name.
   - The scan does not model that read. The only bound is the part budget (256 MiB), so a value of hundreds of MiB can be joined at upload time.
   - The fix is small and has the same shape as `Shared`: a third machine in `Cells`. Same family as P1-a, so I'm reporting it rather than leaving it for recheck 3 to trip the L42 stopping rule.
   - **This needs a ruling.**
2. **Files changed:**
   - New: `cells.rs`, `strings.rs` and `tests/versions.rs`.
   - Edited: `runs.rs`, `check.rs`, `workbook.rs` (two `mod` lines), `tests.rs` (one `mod` line), `tests/cells.rs`, `tests/budget.rs` and `Cargo.toml`.
