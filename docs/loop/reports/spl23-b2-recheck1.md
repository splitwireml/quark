# SPL-23 batch 2, recheck round 1

Worker: `spl23-b2-recheck1`, a fresh instance of the `spl23-b2-review` role. I read the review, ledger L39, `spl23-b2-fix1.md` and the new `check.rs`, `runs.rs` and `workbook.rs`. I also read the code the fix depends on: calamine 0.36.1 (`xlsx/mod.rs` path resolution, `read_string_with_bufs`, `cells_reader.rs`) and quick-xml 0.41 (`PiParser`, `BangType`, `read_with`, `read_bang_element`).

The probes ran against `target/debug/quark-dev-server`, rebuilt from the current tree at 22:58. That is after the last source edit at 22:48. Each probe uploads a crafted file to `/api/nodes/upload` and, where noted, confirms `Sheet1`. Peak memory is from `/usr/bin/time -l`. A watchdog killed the server above 1.0 GiB of RSS, polling every 10 ms. It never fired: the highest peak was 773 MB. The scripts are in `/private/tmp/claude-501/s/723398706371/scratchpad/probe/` (`gen.py`, `run.sh`).

**Verdict: `fix`.** P0, P2-a, P2-b and P2-c are fixed. P1 is only partly fixed. The cap limits each XML event, but calamine joins many events into one cell. So a 64 MiB data cell split by `<!---->` gets in with the same 684 MB peak as before the fix.

## Status of the review findings

| Finding | Status | Evidence |
|--|--|--|
| P0, relocation | **fixed** | All six layouts below answer 422 |
| P1, big data cell | **open** | Split cells get in, see below |
| P1, 4 MiB header cell | **fixed** | 422; header names are capped |
| P2-a, media | **fixed** | 300 MiB `xl/media/image1.png`: 201 in 31 ms, confirm 200, 12 MB peak |
| P2-b, check then reopen | **fixed** | `open` (`workbook.rs:186-192`) uses one `File`. It checks through `&mut BufReader`, then `rewind()`, which also drops the buffer, and hands calamine the same reader |
| P2-c, 400 on open | **fixed** | Swapping the staged file for an oversized one before confirm: 422 "Workbook is too large to open" |

### P0: fixed

**Shared strings.** Each file below puts a 300 MiB string table in a different layout. All answer 422 within 40 ms at about 20 MB peak, because the 1 MiB event cap trips first.

| Layout | Result |
|--|--|
| Under `xl/worksheets/` (the original repro) | 422 |
| At the zip root (`Target="workbook.xml"`) | 422 |
| Absolute `Target="/xl/worksheets/workbook.xml"` | 422 |
| Backslash and mixed case: `xl\worksheets\SharedStrings.XML` | 422 |

To test the budget itself and not the event cap, I also used 300 strings of just under 1 MiB under `xl/worksheets/`. It answers 422 in 2.06 s, at 20 MB peak.

**Sheet paths.** Each sheet target form below was checked twice: once with a tiny sheet, to prove calamine reads the layout (201, then confirm 200), and once with a 2 MiB single-run cell (422). The basename rule matches calamine in every case:

| Form | Target |
|--|--|
| Absolute | `/media/sheet1.xml` |
| `./` | `./sheet1.xml`, entry `xl/./sheet1.xml` |
| `../` | `../other/sheet1.xml`, entry `xl/../other/sheet1.xml` |
| Percent-encoded | `sheet%31.xml` (calamine does not decode it) |
| Backslash | `media\sheet1.xml`, which calamine finds through its exact-name fallback |
| No `xl/` prefix | Office document `book.xml`, sheet `data.bin` |
| Sheet named like media | `media/s1.png` |

**Why the target reader holds.** I read `add_targets` against calamine.

- Each quoted value is a whole piece when the text is split on its own quote character, so splitting on both `"` and `'` covers both quote styles.
- `&`, any byte outside printable ASCII (which covers UTF-16 and a BOM), and any `encoding` label other than `utf-8` all fall back to scanning every entry.
- A target ending in `/` gives an empty basename on both sides, so it is still matched.
- Quark calls only `sheet_names` and `worksheet_cells_reader`; `rg` finds no `load_tables`, `worksheet_range` or `merged_regions`. So no other relationship file (`sheet1.xml.rels`, tables) is ever read.

### P1: open. The cap limits each XML event, but calamine joins events into one cell

**The single-run repros are fixed.** A 64 MiB data cell and a 4 MiB header cell both answer 422 in 37 ms.

**Splitting the cell gets past the cap.** In each file below, the cell holds 64 MiB of text split into 512 KiB pieces. Each piece is a separate event under the cap.

| What splits the 64 MiB data cell | File | Upload | Confirm | Peak RSS |
|--|--|--|--|--|
| `<!---->` (16 MiB cell) | 17,816 B | 201 | 200 in 0.56 s | 212 MB |
| `<!---->` | 67,361 B | 201 | 200 in 2.1 s | **714 MB** |
| `<![CDATA[]]>` | 67,990 B | 201 | 200 | 715 MB |
| `<?p?>` | 67,300 B | 201 | 200 | 715 MB |
| Rich text, many `<r><t>…</t></r>` runs | 67,876 B | 201 | 200 | 715 MB |
| `<!---->`, header cell in row 1 | 67,340 B | 201 | 200 | 183 MB |

The data cell costs the same as the review's unsplit 64 MiB cell (713 MB). Memory grows linearly with the cell, about 11 bytes for each inflated byte. A 3 MB file can still hold a cell of about 3 GiB, which needs about 30 GiB of memory.

The header cap works: the same 64 MiB as a header costs 183 MB, where the review measured about 230 bytes per inflated byte. But calamine still builds the whole value before Quark caps it, so the cost is still linear.

**Mechanism:**

- In `read_string_with_bufs` (calamine `xlsx/mod.rs:2900-2926`), the loop inside `<t>` appends every `Text`, `CData` and `GeneralRef` event to `value`, and skips every other event: comments, PIs and other elements.
- `text_buf` is cleared once before that loop, not on each pass, so it also keeps every raw byte of the element.
- Every `<t>` inside one `<is>` or `<si>` is then appended to `rich_buffer`.
- The `<v>` loop in `read_value` (`cells_reader.rs:595-599`) also joins its text events.

So the per-event cap does not limit a cell. The scanner is right about what quick-xml calls an event. What calamine buffers is a whole element.

**Fix.** Bound each cell, not each event. Extend `Runs` to measure every element calamine reads as one value, from its start tag to its end tag. That means `c` in a sheet, and `si` in the shared strings, where rich-text runs are joined. Match the local name, with any prefix, because calamine matches on `local_name`.

- Fail when one element spans more than `budget.run`.
- A cell with no end tag runs until the cap.
- The current per-event rule can stay alongside, for markup outside cells.
- `<c/>` needs no special case, because calamine sets `expand_empty_elements`.
- Excel's limit of 32,767 characters, even fully escaped, fits well inside 1 MiB of XML.

Tests: a 2 MiB inline cell split by `<!---->` must fail, and so must a 2 MiB rich-text `<is>` and a 2 MiB `<si>`.

## New findings

### N1 (P1, predates this diff): repeating one shared string grows memory without bound

The file is 2.6 KB. It holds one shared string of just under 1 MiB and a header row of 32 columns. Each data row is 32 `<c t="s"><v>0</v></c>` cells that all point to that one string.

| Data rows | File | Confirm | Peak RSS |
|--|--|--|--|
| 1 | 2,606 B | 200 in 0.39 s | 290 MB |
| 2 | 2,612 B | 200 in 0.72 s | 529 MB |

Each extra row adds about 240 MB and only a few bytes to the file. No inflation or event cap can bound this, because the copies are made after calamine: `cell_text` builds one `String` per cell, then `values`, the appender, DuckDB and the typed cache copy it again.

A smaller case with the same cause: 64 inline cells of just under 1 MiB in one row (68,604 B) peak at 773 MB.

Even with N1's per-cell cap, 32 KiB per reference is about 1,600 times the size of a reference in the sheet XML, before compression. So only a budget on the total holds.

**Recommendation** (a ruling for the orchestrator):

- Add a per-import budget on the total bytes of cell text in `stage_sheet` (the sum of `cell_text` lengths), failing with `WorkbookTooLarge`.
- Bound DuckDB's memory on the import connection.
- This is the same T1 outcome as SEC-3, but outside this diff. Fold it into batch 2b, which already changes `stage_sheet` for SEC-18, or open a new SEC item. The budget value needs a ruling; check it against a real wide workbook first (SPL-24).

### N2 (P2): the check holds `workbook.xml.rels` whole, plus a lowercased copy

The probe pads `xl/_rels/workbook.xml.rels` with 16 KiB comments, so every event stays under the cap.

| Padding | File | Upload | Peak RSS |
|--|--|--|--|
| 64 MiB | 76,649 B | 201 in 2.6 s | 141 MB |
| 250 MiB | 296,093 B | 201 in 10.2 s | **532 MB** |

The cost repeats on every `open`: staging, and once per imported sheet. It is within the ceiling L33 accepts for one whole part, but the fix is one line. A real `workbook.xml.rels` is a few KB. Give relationship files their own small limit, for example 1 MiB, so an oversized one is rejected before it is buffered.

### N3 (P2, cost): staging scans every sheet that it never opens

Staging calls only `sheet_names`, which never opens a sheet. `open` still scans every sheet. See Cost below. The options:

- Skip the sheet pass when only sheet names are listed. This is safe, because every import calls `open` again and gets the full check.
- Add a `memchr` fast path for the `Text`, `Comment` and `CData` states of `Runs::feed`. The per-byte loop is slow in debug builds.
- Accept the cost.

## Cost

The workbook has 50,000 rows and 10 columns, half text and half numbers: 1.28 MB, which inflates to 18 MB of XML. Both binaries are debug builds. The baseline is HEAD (`e2f1049`, no check), built in the scratchpad from `git archive`. Each figure is the median of 5 runs.

| | HEAD | Now | Change |
|--|--|--|--|
| Upload (staging) | 35 ms | 220 ms | +185 ms, about 6× (N3) |
| Confirm (import) | 2.96 s | 3.11 s | +150 ms, about 5% |
| Peak memory | 56.8 MB | 56.7 MB | none |

The check scans about 100 MB/s in debug. A release build will be much faster, but I did not build one: duckdb's release build takes too long for this round.

## Test runtime

`oversized_workbook_upload_is_422_and_leaves_no_node` takes **8.9 s** on its own in a debug build. In the full run, the lib binary takes 21.8 s.

**It is acceptable, so keep the real budget.** This is the only test that drives the real `BUDGET.part` end to end. Injecting a budget into the routes would add `AppState` plumbing to save about 9 s.

If the time matters, two cheap options:

- Send the real-budget bomb to one route only, and a 2 MiB single-run cell to the other. That halves the time.
- The `memchr` fast path in N3, which also speeds up real uploads.

## Bypass attempts on the new rules

**Basename list.** It held against absolute, `./`, `../`, percent-encoded, backslash and no-`xl/` targets, and against relocated whole parts. See P0.

**Event cap.** I compared `Runs` with quick-xml 0.41 on each point, and it matches:

| Markup | quick-xml | `Runs` |
|--|--|--|
| Processing instruction | `PiParser(false)` is fed from the `?`, so `<?>` closes | Ends there too |
| Comment | Closes at the first `-->`, at a total length of at least 7 (`<!---->`) | Same rule, including the split cases `-\|->` and `--\|>` |
| CDATA | Closes at the first `]]>`, with no minimum length | Same |
| End tags | `ElementParser`, which honours quotes | Same |
| Text | Ends at `<` and at `&` | Ends at `<` only, so it overcounts (fails closed) |

- A 128 KiB comment, CDATA, PI or attribute value is rejected (the fix's unit tests), and so is a single-run cell over many 64 KiB read chunks (`cell 64`). `Runs` keeps its state across `feed` calls, so where the deflate blocks split a run does not matter.
- The bypass is not in the scanner. It is calamine joining events: P1 above, and the near-cap cells in N1.

**Header cap.** It holds. A 4 MiB single-run header gives 422. A 64 MiB split header becomes a column letter and costs 183 MB, all of it from building the value before the cap. The fix's unit test pins 255 bytes kept, 256 bytes replaced by the letter, and a later real `B` de-duplicated as `B_2`.

## Gate

Both run with rustup's toolchain and `CARGO_INCREMENTAL=0`.

- **`docs/loop/gate.sh quick workbook_check oversized_workbook`:** `== GATE PASSED`.
  - fmt, clippy and the architecture test pass.
  - All 16 `workbook_check_*` tests pass (they ran in the full run).
  - The `oversized_workbook` filter matched 2 tests: `oversized_workbook_upload_is_422_and_leaves_no_node` and `opening_an_oversized_workbook_node_is_422`. Both pass.
- **`cargo test -p quark-core --locked`:** exit 0. Across 17 test binaries: **529 passed, 0 failed, 17 ignored**. The lib binary accounts for 480 of the passes, and the 17 ignored are the same as before.

## Probe hygiene

- Every server ran in a throwaway `--data-dir` in the scratchpad, deleted afterwards. All peaks stayed under 1 GiB.
- The HEAD baseline was built from `git archive` into the scratchpad, with its own target folder.
- In the repo I wrote only this report, plus `target/`: the gate, the test run and the dev-server rebuild.
