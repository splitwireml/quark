# SPL-23 b6b recheck round 1 (worker spl23-b6b-recheck1)

**Verdict: `fix`.** P2-a, P2-b and P2-c are fixed. N1 is only half fixed:
- The depth cap stops the reviewer's repro, and every depth variant I tried.
- But quick-xml keeps the full **name** of each open tag, and a name can be up to the 1 MiB run cap. So 1,000 levels can still hold about 1 GiB of names.
- A 2.0 MB upload with ~1 MiB names nested 990 deep, plus cell text just under its budget, pushed the server past the 2.5 GiB watchdog on confirm. That's the same failure as N1, so it stays a P1.

The fix is one more check in the same `parse` match (N1b below).

## Findings

### N1b (P1, the rest of N1): the depth cap doesn't bound the bytes of open tag names

- **Where:** `check.rs` `parse`. quick-xml 0.42 `emit_start` (`reader/state.rs:337-338`, `352-353`) pushes `event.name()` onto `opened_buffer` for every `Start`, including expanded empty tags. So the stack holds the sum of the open names' lengths, not just a count.
  - `MAX_DEPTH` bounds the count at 1,000.
  - `Runs` bounds each tag, so each name, at 1 MiB.
  - Together they allow about 1,000 × 1 MiB = 1 GiB of `opened_buffer`. String doubling makes the transient footprint larger still.
  - A sheet has no size cap, so the input can be that big. calamine's `next_cell` reads `<c>` at any depth, so cells inside the nesting still import while calamine's own stack is full.
- **Failure scenario** (debug `quark-dev-server`, upload then confirm, footprint watchdog at 2.5 GiB):

| Probe | Upload size | Upload | Confirm | Peak footprint |
|--|--|--|--|--|
| 990 nested tags, each name 1 MiB − 64 B, inside `<sheetData>`, never closed | 1,013,009 B | 201 | 200 in 27 s | **2.09 GiB** |
| The same, closed | 2,025,196 B | 201 | 200 in 47 s | **2.09 GiB** |
| No nesting; 255 cells referencing one shared string of 1 MiB − 64 B (cell-text budget) | 4,152 B | 201 | 200 | 1.88 GiB |
| **The nesting plus those 255 cells inside it** | 2,027,983 B | 201 | **no response: watchdog killed the server at 3.06 GiB** | — |

- **Fix:** on every `Event::Start` in `parse`, fail with `WorkbookTooLarge` when `tag.name().as_ref().len()` passes a small fixed cap, for example `MAX_NAME = 1_024`. That bounds the stack at about 1,000 × 1 KiB = 1 MiB. The longest name in real OOXML is about 30 bytes (`x14:conditionalFormattings`).
  - This is simpler than tracking a byte sum. It needs no stack of lengths, because only `Start` names are pushed and `End` truncates by index.
  - The check runs first, so it also guards calamine's own stack.
- **Test:** a sheet holding one `<{name}>` whose name is exactly the cap passes, and a name one byte longer is refused. Check this in a whole part (`theme1.xml`) and in a sheet.

## The four original findings

### N1 (depth): fixed for every count variant

The counter matches quick-xml's stack exactly:
- `Start` (including expanded `<a/>`) pushes once.
- `End` pops once, whatever its name, because `check_end_names` is off.
- An unmatched `End` is an error, since `allow_unmatched_ends` defaults to false. The check and calamine both stop there.
- calamine 0.39 uses the same four config values (`xlsx/mod.rs:3100-3104`).

| Probe | Upload | Confirm | Peak |
|--|--|--|--|
| Control: small valid workbook | 201 | 200 | 11 MB |
| **Reviewer's N1 repro:** one cell, then `<a>` for 2.6 GiB after `</sheetData>` (2,651,804 B) | 201 | **422** in 0.011 s | 11 MB |
| Whole part: 100 MiB of `<a>` in `theme1.xml` | **422** | — | 5 MB |
| Sheet: `<a><!--x--><![CDATA[y]]><?p q?>` repeated (comment, CDATA and PI with nesting) | 201 | **422** | 10 MB |
| Sheet: 100 MiB of self-closing `<a/>` (expanded to Start+End, net 0) | 201 | 200 in 47 s | 12 MB |
| Sheet: `<a><b></a>` repeated (mixed names, net +1) | 201 | **422** | 10 MB |
| Sheet: `<a></b>` repeated (mismatched names, net 0) | 201 | 200 | 12 MB |
| Sheet: `<x:a xmlns:x="u">` nesting (namespace declaration on each) | 201 | **422** | 10 MB |

The 47 s for 100 MiB of `<a/>` is the existing large-sheet CPU class (sheets have no size cap). It's not new, and memory stays flat.

### P2-a: fixed

- `zip_problems` reads `Cargo.lock` with `tomllib`. It flags any `zip` below 9.0.5 other than 6.0.0, and any crate other than `libduckdb-sys` that needs zip 6.0.0. It handles both the bare `"zip"` form and the `"zip 6.0.0"` form.
- The 5 parametrized cases cover the unpatched and the runtime-use paths.
- `test_zip_6_is_not_in_the_runtime_graph` closes the gap that `Cargo.lock` can't show, which is build versus normal edges.
- One thing to know, not a finding: that test skips on any `cargo tree` failure. That includes zip 6.0.0 leaving the graph entirely, which would be a safe outcome.

### P2-b: fixed

| Probe | Upload | Confirm | Peak |
|--|--|--|--|
| 3,000 entries `x{i}/_rels/.rels`, 1 MiB of whitespace each (3,431,287 B) | **422** in **0.074 s** (49 s before the fix) | — | 9 MB |
| 3 extra 1 MiB `.rels` plus the real one, under 4 MiB together | 201 | 200 | 14 MB |

- **No underflow:** `left -= read` is safe because `read ≤ allowed ≤ left`.
- **Once the 4 MiB is spent:** `take(1)` refuses any non-empty `.rels`. Empty ones cost nothing.
- **If padding comes first in zip order:** the real `_rels/.rels` gets refused, which fails closed.

### P2-c: fixed

- `BUILT_IN_CODE = 64` covers id 44's 50 bytes, and `"General"` for unknown ids (L72).
- `Styles` counts every `<xf>`, in both `cellStyleXfs` and `cellXfs`.
- The doc line notes that `Vec<Style>` growth roughly doubles the footprint.
- I didn't re-probe it, because the change only tightens the bound.

## Real workbooks still import

I made a workbook with openpyxl 3.1.5, then added a worksheet `extLst` by hand: an x14 data bar, `extLst > ext > x14:conditionalFormattings > … > x14:cfvo`, about 9 deep inside `<worksheet>`. I also added a styles `extLst`.
- **Sheet 1:** 200 rich-text cells with mixed bold, italic, colour and size runs.
- **Also in the workbook:** conditional formatting (a data bar and a colour scale), a data validation, a comment with its VML drawing, freeze panes and an autofilter.
- **Sheet 2:** a cross-sheet formula.
- **Result:** upload 201, confirm of both sheets 200, peak 16 MB.

The gate's `xlsx` export round-trip tests (rust_xlsxwriter output read back by calamine) also pass.

## The fix diff

The only new problem is N1b. I re-read `check.rs`, `parts.rs` and `styles.rs`, and the three new tests in `tests/versions.rs`:
- The depth test pins exactly 1,000 passing and 1,001 refused, with the wrapper elements counted.
- The `.rels` test pins the 4 MiB total through both `check_workbook` and `sheet_names`.
- The styles test pins at least `size_of::<Style>() + 50` per `<xf>`.

## Gate

- **`docs/loop/gate.sh quick workbook xlsx`:** GATE PASSED, exit 0.
  - Architecture: 11 passed.
  - `workbook`: 91 passed.
  - `xlsx`: 8 + 1 passed.
  - The 1M-row export timing test is ignored, as before.
- **`cargo test -p quark-core --locked`:** exit 0, with 589 passed, 0 failed and 17 ignored.

## Setup

- **Server:** debug `target/debug/quark-dev-server`, as built by the fix worker from this tree, with fresh data directories for each run.
- **Measurement:**
  - The server ran under `/usr/bin/time -l`.
  - A watchdog polled `footprint -p <pid> -f bytes` every 0.2 s and killed the server above 2,684,354,560 bytes.
- **Inputs:** I generated all of them with Python `zipfile`. I've deleted the scratch files.
