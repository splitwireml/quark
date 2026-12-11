# SPL-23 batch 2b, import memory: recheck round 1

Worker `spl23-b2b-recheck1` (Claude), the same reviewer role as `spl23-b2b-review.md`, run as a fresh instance. Brief: `docs/loop/briefs/spl23-b2b-recheck1.md`. Binding: L53 and L54. Read-only. Nothing committed.

**Verdict: `fix`.** Every repro in the brief now passes. Over-budget sheets get the 422, and every single-sheet case peaks at 1.32 GiB of footprint or less. But there is one new P1: the budget resets for each sheet, so one 7 KB workbook with 8 sheets, each under the budget, went past 2.5 GiB of footprint and was killed by the watchdog. There is also one new P2: a duplicate `r` attribute gets past the row check.

| Finding | Status |
|--|--|
| P1-1, the budget doesn't bound memory (single sheet) | **fixed** under L54 |
| P2-1, unchecked row arithmetic | **open (partly fixed)**: the review's six probes are fixed, but a duplicate `r` gets past the check (N2) |
| P2-2, SEC-18 overstates the fix | **open (partly fixed)**: most of it is corrected, but three statements are now wrong (N3) |
| P2-3, numeric cells formatted twice | left for SPL-24 under L53, not rechecked |
| **N1 (new, P1)**: the per-sheet budget lets a many-sheet workbook pass 2.5 GiB | open |
| **N2 (new, P2)**: a duplicate `r` on `<c>` gets past the row check: 500 in debug | open |
| **N3 (new, P2)**: SEC-18 is out of date | open |
| N4 (new, nit): the 422 text doesn't name the sheet, and it hardcodes "256 MiB" | open, nit |

## Setup

- Debug `target/debug/quark-dev-server` built from this tree (`cargo build -p quark-core --bin quark-dev-server --locked`), with a fresh data directory for each run.
- Each run ran under `/usr/bin/time -l`. It uploaded to `/api/nodes/upload`, then confirmed on `/api/nodes/upload/{id}/confirm`.
- A watchdog polled `footprint -p` every 0.2 s and killed the server above 2.5 GiB (2,684,354,560 bytes).
- "Peak footprint" is the `peak memory footprint` line from `time -l`.
- The inputs follow the review's shape:
  - one cell string of 1 MiB − 64 bytes, shared (`t="s"`) or inline (`inlineStr`);
  - a 32-column inline header (`c00`…`c31`);
  - N rows of 32 cells.
- "Just under" is 8 rows (256 MiB − 16 KiB of text, plus a 96-byte header). "Just over" adds one cell, which is about 1 MiB more.

## 1. P1-1 under L54: fixed

| Repro | File | Cell text | Confirm | Time | Peak RSS | Peak footprint |
|--|--:|--:|--|--:|--:|--:|
| 8 rows, shared (just under) | 3.6 KB | 255.98 MiB | **200**, imported | 4.8 s | 1.34 GiB | **1.32 GiB** |
| 8 rows + 1 cell, shared (just over) | 3.6 KB | 257 MiB | **422** | 0.6 s | 1.00 GiB | **0.98 GiB** |
| 40 rows, shared | 5.8 KB | 1.25 GiB | **422** | 0.6 s | 1.00 GiB | **0.98 GiB** |
| 80 rows, shared | 8.3 KB | 2.5 GiB | **422** | 0.6 s | 1.00 GiB | **0.98 GiB** |
| 8 rows, inline (just under) | 272 KB | 255.98 MiB | **200**, imported | 9.1 s | 1.35 GiB | **1.32 GiB** |
| 8 rows + 1 cell, inline (just over) | 273 KB | 257 MiB | **422** | 6.6 s | 1.00 GiB | **0.98 GiB** |
| 40 rows, inline | 1.35 MB | 1.25 GiB | **422** | 17.6 s | 1.00 GiB | **0.98 GiB** |
| 80 rows, inline | 2.7 MB | 2.5 GiB | **422** | 30.7 s | 0.99 GiB | **0.98 GiB** |

- Every over-budget case answers 422 with the new message. Every case peaks under 2.5 GiB, and no case was killed by the watchdog.
- That replaces SEC-18's "inferred, not re-measured" line. A rejection peaks at 0.98 GiB, and a sheet just under the budget at 1.32 GiB.
- A rejection leaves only the upload on disk; the partial cache is removed. An import just under the budget leaves about 740 MB of cache.
- The 422 travels intact through the real confirm path. `open_failed` finds `SheetTextTooLarge` under the `anyhow` context layers, not only in the unit test.

## 2. P2-1: partly fixed. The review's probes pass, but a duplicate `r` gets past the check

The review's table, rerun (each one a 201 upload followed by a confirm):

| Input | Before | Now |
|--|--|--|
| `<c r="A99999999999">` | 500, `mod.rs:2853` | **422**, no panic |
| `<row r="99999999999">` | 500 | **422** |
| `<dimension ref="A1:A99999999999"/>` | 500 | **422** |
| `<dimension ref="B2:A1"/>` | 500, `mod.rs:2792` | **422** |
| `<row r="4294967295">…</row><row>…</row>` | 500, `cells_reader.rs:266` | **422** |
| 16,385 `<c>` without `r` in one row | 422 | 422 |
| `<row r="1048576">…</row><row>…</row>` (extra) | — | 200, no panic |
| `dimension A1:A1048576` + cell `A1048576` (extra) | — | 200 |

The `check_reference` logic matches calamine's `get_row_and_optional_column` byte for byte (ASCII letters, then digits). The `XFD` and 1,048,576 caps make every later `+ 1` in calamine and in `workbook.rs` safe.

### N2 (new, P2). A duplicate `r` on `<c>` gets past the row check

**Where.** `cells.rs` reads `tag.try_get_attribute(b"r")`, and quick-xml returns the **first** `r`. calamine reads cells through `get_attrs!(c_element, b"r" => r, b"s" => s, b"t" => t)` (`cells_reader.rs:271`, `attrs.rs:153`), which keeps the **last** `r` unless it has already found `s` and `t`.

**Failure scenario.** `<c r="A2" r="A99999999999"><v>1</v></c>`: the upload answers 201, then the confirm answers **500 `Internal error`**, with the panic at `calamine-0.36.1/src/xlsx/mod.rs:2853:38` (multiply with overflow). In release it wraps silently, as in the original P2-1.
- The column variant (`r="A2" r="ZZZZ2"`) gives 200 on a non-first row, because the cell is out of range and dropped.
- On the first row, `sheet_width` still bounds the width, so I found no memory effect.
- `<row r="2" r="99999999999">` is safe: calamine's `raw_attr` also takes the first `r`.

**Fix.** In the preflight, reject a `<c>`, `<row>` or `dimension` that has a duplicate attribute. Iterating `tag.attributes()`, which quick-xml checks by default, raises `AttrError::Duplicated`. Alternatively, check every `r`. Add one test.

## 3. P2-2 and SEC-18: partly fixed

What fix1 and fix2 got right:
- The heading now reads "partially fixed".
- The garbled sentence is split.
- The stale watchdog line is replaced with Info 1.
- The new row checks, the flush, the 1 GiB limit and the 256 MiB budget are described accurately.

### N3 (new, P2). SEC-18 is out of date

- "that footprint is inferred from the 256 MiB measurement, not re-measured": it is now measured. A rejection peaks at 0.98 GiB, and an import just under the budget at 1.32 GiB (section 1).
- "The XML preflight checks every cell reference": true of the first `r` only (N2).
- Residual: it presents the per-sheet budget as keeping the peak under 2.5 GiB. That holds for one sheet but not for a workbook (N1). Its disk note should also give the per-sheet figure: about 740 MB of cache per 256 MiB sheet, and 2.5 GB at the kill in the 8-sheet run.

## 4. The 422 message

> This sheet has more cell text than Quark can import from a workbook (256 MiB). Save it as CSV and import that instead.

It is clear and correctly worded. "256 MiB" matches `CELL_TEXT = 256 << 20` (binary units, correct). The advice to save as CSV fits, since CSV is per sheet. It matches the plain tone of the other 422s. Ali still has to sign off (L54).

### N4 (nit)

- **The message doesn't name the sheet.** When several sheets are confirmed, "This sheet" doesn't say which one. Consider "Sheet “{name}” has more cell text…".
- **"256 MiB" is a literal.** It is written separately from `CELL_TEXT`. The memory test checks for the literal "256 MiB" and the ledger test checks the constant, so if the constant changed alone, the message would go stale. Deriving it (`CELL_TEXT >> 20`) would keep the two in step.

## 5. What's new in the diff

### N1 (new, P1). The budget resets for each sheet, so a many-sheet workbook passes 2.5 GiB

**Where.** `workbook_import.rs` `build` calls `stage_sheet` once for each selected sheet. Each call starts a fresh `CELL_TEXT` budget (L48). The memory from earlier sheets isn't returned: L54's "about 1 GB of heap stays dirty after staging" accumulates.

**Failure scenario.** I copied the just-under-budget shared sheet (`s8u`) N times into one workbook, with one shared string, and confirmed every sheet:

| Sheets | File | Confirm | Time | Peak RSS | Peak footprint | Disk |
|--:|--:|--|--:|--:|--:|--:|
| 1 | 3.6 KB | 200 | 4.8 s | 1.34 GiB | 1.32 GiB | 745 MB |
| 2 | ~4.5 KB | 200 | 4.4 s | 1.87 GiB | 1.59 GiB | 1.0 GB |
| 4 | 6.8 KB | 200 | 12.6 s | 2.41 GiB | **2.30 GiB** | 1.5 GB |
| 8 | ~9 KB | **killed by the watchdog, no response** | 18.9 s | 2.54 GiB | **2.88 GiB** (killed at 3.10 GB) | 2.5 GB at kill |

- The peak grows by about 0.3 GiB for each sheet, and nothing caps the number of sheets in one confirm.
- This is N1 again at the workbook level: a few KB of upload asks for unbounded memory and disk. The single-sheet target holds, but the 2.5 GiB requirement doesn't hold for a workbook.
- The review recorded this as a disk-only note, citing L48's claim that "the memory limit backstops imports of many sheets". That claim is now measured false for footprint.

**Fix (suggested, the orchestrator's call, since it reverses L48).**
- Make `CELL_TEXT` a budget for the whole import: carry the remaining budget across the sheets in `build`, instead of resetting it for each one. That is one counter threaded through `stage_sheet`.
- Then reword the 422, for example "These sheets have…", or name the sheet that crossed the budget.
- This bounds disk as well, at about 750 MB.
- The alternative is to cap the number of sheets per confirm, which bounds the peak less tightly.
- Then measure the 8-sheet repro again.

No other new issues:
- The flush accounting counts the same bytes that are appended.
- `sheet_width` uses checked arithmetic.
- Moving `Rows` into `rows.rs` didn't change behaviour: the charge still comes before the clone.
- The `is::<SheetTextTooLarge>()` branch comes before `WorkbookTooLarge`, so the SEC-3 messages are unchanged. The probes above confirm that `Workbook is too large to open` is still the answer for the reference and width cases.

## Gates (run by me, after all the probes)

```
docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook
```
**`== GATE PASSED`.**
- fmt and clippy passed. Architecture: 11/11.
- `memory::` 15, `memory_limit` 1, `ole` 1, `workbook_check` 26, `oversized_workbook` 3.

`CARGO_INCREMENTAL=0 cargo test -p quark-core --locked`: exit 0. **559 passed, 0 failed, 17 ignored**. That is 551 + 7 (fix1) + 1 (fix2).
- Lib: 510.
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
| perf_acceptance | 0 passed, 17 ignored |

- Doc-tests: 0.

## Notes

- The generators (`mk.py`, `raw.py`, `multi.py`), the harness (`run.sh`), the inputs and the logs were in my session scratchpad. All are deleted after this report.
- Each run's data directory was deleted right after it ended. Disk use peaked at about 2.5 GB during the 8-sheet run.
- No servers are left running.
- No repo files changed except this report. The only other writes were the debug build and test artifacts in `target/`.
