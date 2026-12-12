# SPL-23 batch 2, recheck round 2

Worker: `spl23-b2-recheck2`, a fresh instance of the `spl23-b2-review` role. I read `spl23-b2-recheck1.md`, ledger L41, `spl23-b2-fix2.md`, the current `check.rs`, `runs.rs` and `workbook.rs`, and the calamine 0.36.1 code they mirror: `xml_reader`, `read_shared_strings`, `read_string_with_bufs`, and `next_cell` and `read_value` in `cells_reader.rs`. I also read quick-xml 0.41's `read_to_end_into`.

**How the probes ran.** Each probe ran against `target/debug/quark-dev-server`, rebuilt from the current tree at 23:21, after the last source edit. Each one uploads a crafted file to `/api/nodes/upload`, then confirms `Sheet1`. The figures come from `/usr/bin/time -l`:

- **RSS** is the maximum resident set size.
- **Footprint** is macOS's "peak memory", which also counts compressed memory.

A watchdog killed the server above 2 GiB of RSS. The scripts are in `/private/tmp/claude-501/s/817608604989/scratchpad/probe/`: `gen.py` (recheck1's generator plus a `CASES` table) and `run.sh`.

**Verdict: `fix`.** The split-event repros, N2 and N3 are fixed. The per-cell cap can still be bypassed. `Cells` loses track of which cell calamine is in, so a 64 MiB cell gets in from a 67 KB file and peaks at 750 MB, the same as before batch 2 (new P1-a). I also found two crashes that predate this diff. A 1.5 KB file aborts the whole process (P1-b), and a 1.2 KB file grows memory without bound (P1-c).

## Status of the earlier findings

| Finding | Status | Evidence |
|--|--|--|
| P1, cell split into many events | **open** | The four recheck1 repros now answer 422. The cap is still bypassable through context desync, see P1-a |
| N2, `workbook.xml.rels` held whole | **fixed** | 64 MiB and 250 MiB of comment padding: upload 422 in 40–48 ms, about 20 MB RSS. Before: 141 MB and 532 MB |
| N3, staging scans every sheet | **fixed** | Upload of a 2 MiB-cell workbook: 201 in 31 ms, then confirm 422. Upload of the 50,000-row workbook: 35 ms, the same as HEAD's 35 ms. Before: 220 ms |
| P0, P1 header cell, P2-a/b/c | fixed (recheck1) | Not rerun. Nothing in fix2 touches them |
| N1 | open, out of scope (L41, batch 2b) | Numbers below |

### The P1 split-event repros

| Repro (64 MiB cell, 512 KiB pieces) | Upload | Confirm | RSS / footprint |
|--|--|--|--|
| Split by `<!---->` | 201 | 422 in 48 ms | 37 MB / 9.7 MB |
| Split by `<![CDATA[]]>` | 201 | 422 | 37 MB / 9.6 MB |
| Split by `<?p?>` | 201 | 422 | 38 MB / 9.8 MB |
| Rich text, many `<r><t>` runs | 201 | 422 | 38 MB / 9.8 MB |

## New findings

### P1-a (open, in this diff): `Cells` loses track of the cell calamine is in, so the cap is bypassed

calamine's per-cell value buffer is still unbounded. In a `t="str"` or `t="d"` cell, `<v>` joins every text event until `</v>` (`cells_reader.rs:593-606`). So the cap only holds if `Cells` knows, at every event, that calamine is inside a cell. Two gaps break that.

1. **`<f>` swallows `</c>`.** calamine reads `<f>` with `read_to_end_into` (`cells_reader.rs:609-612`), and reads a `<v>` of type n, s, b, e or none the same way. That call skips every event up to the `</f>` with the same name at depth 0, including `</c>`. `Cells` does not model `<f>`. When it sees that `</c>`, it leaves the cell and resets the count, while calamine is still in the cell.
2. **A string outside a cell.** `Cells` opens a string on `<si>` or `<is>` anywhere, even outside a cell in a sheet, where calamine's `next_cell` loop ignores both. While that string is open, `Cells` won't enter a `<c>` (the `b"c" if self.string.is_none()` arm). The stray `</si>` or `</is>` then closes the string. At that point calamine is in the cell, and `Cells` is not.

After either gap, `Cells` refuses to open `<v>`, because of `b"v" if self.is_in_cell`. It also counts nothing, because it is neither in a cell nor in a string. calamine joins the whole value.

| Probe: row 2 is the prefix, then 64 MiB in 512 KiB pieces split by `<!---->`, then `</v></c>` | File | Upload | Confirm | RSS / footprint |
|--|--|--|--|--|
| `desync_f`: `<c r="A2" t="str"><f></c></f><v>` | 67,353 B | 201 | **200** in 2.1 s | **782 MB / 751 MB** |
| `desync_si`: `<si><c r="A2" t="str"></si><v>` | 67,354 B | 201 | **200** in 2.0 s | 782 MB / 751 MB |
| `desync_is`: `<is><c r="A2" t="str"></is><v>` | 67,354 B | 201 | **200** in 2.1 s | 782 MB / 751 MB |
| `desync_d`: `<c r="A2" t="d"><f></c></f><v>` | 67,351 B | 201 | **200** in 1.9 s | 782 MB / 751 MB |
| `desync_si`, 16 MiB | 17 KB | 201 | 200 | 229 MB / 197 MB |

Memory grows linearly with the cell, as in recheck1: about 11 bytes per inflated byte. So a 3 MB file still reaches tens of GiB.

**Fix.** The rule must be that `Cells` is never outside a value while calamine is inside one. Three changes give that:

- **Model calamine's sub-reads inside a cell.** Track `<f>` and `<v>` as open children of the cell. Close each one at the end tag with the same exact name at depth 0, as `read_to_end_into` does. Honour `</c>` only when no child is open.
  - For a `t="str"` `<v>`, calamine stops at the first `</v>`. Closing at depth 0 counts for longer, so it fails closed.
- **Open strings only where calamine does.** In a sheet, `<is>` only inside a cell. In the shared strings, `<si>` only.
  - Or drop the `string.is_none()` guard on `c`, so a `<c>` always opens a cell.
  - Either way, the count must not reset while either side may still be joining.
- **Regression tests.** Add the four probes above as `tests/cells.rs` cases, at 128 KiB against `SMALL`.
  - Better still, add a small differential test. Generate tag soup from `<c t="str">`, `</c>`, `<f>`, `</f>`, `<v>`, `</v>`, `<is>`, `</is>`, `<si>`, `</si>`, `<t>`, `</t>`, `<!---->` and 8 KiB of text. Whenever `check` accepts, every value calamine returns must be at most the cap.
  - `Cells` copies the shape of calamine's loops, so this class of gap is easy to reintroduce.

### P1-b (new, predates this diff): a 1.5 KB workbook aborts the process

`read_shared_strings` calls `self.strings.reserve(n)` with the `uniqueCount` attribute of `<sst>` (calamine `xlsx/mod.rs:351-355`). With `uniqueCount="288230376151711744"`, the allocation fails and Rust aborts:

```
memory allocation of 6917529027641081856 bytes failed
exit=134
```

- This runs inside `Xlsx::new`, so it happens on upload (staging), before any confirm. The file is 1,502 B.
- An abort cannot be caught, so the whole server dies, or the desktop app if `quark-core` runs in-process.
- `uniqueCount="1000000000000"` (24 TB virtual) did not abort on macOS: 201, then 200, at 34 MB footprint. The reserve is lazy, and only a failed allocation aborts.

**Fix.** In `parse`, on a `Start` whose local name is `sst`, read `uniqueCount`. Reject the workbook when that count is more than the part could hold. Each `<si/>` takes at least 5 bytes, so `budget.part / 5` is a sound ceiling. This belongs in `check.rs`, beside the other SEC-3 rules, so it could join this batch. It needs a ruling.

### P1-c (new, predates this diff, N1's family): a 1.2 KB workbook grows memory without bound through column width

`stage_sheet` takes `width` from the first row's first and last column. It then builds `names` (one `String` per column), a `CREATE TABLE` with that many columns, and two `Vec`s of `width` for each row. A first row of `<c r="A1">` plus `<c r="ZZZZ1">` sets the width to 475,254 columns.

| Probe | File | Upload | Confirm | RSS / footprint |
|--|--|--|--|--|
| `r="ZZZZ1"` | 1,240 B | 201 | no answer in 300 s (curl timeout) | 1.97 GB / **17.5 GB** |
| `r="ZZZZZ1"` (12.4 M columns) | 1,241 B | 201 | killed by the watchdog at 2 GiB RSS after 6.4 s | 2.17 GB / 2.47 GB |

- **Probe budget.** The `ZZZZ` probe stayed under the 2 GiB RSS watchdog, but its macOS footprint reached 17.5 GB, with compressed memory and swap. That is over the brief's 2 GiB budget. The watchdog only polled RSS. Nothing was left running afterwards.
- **Not probed.** calamine's column parser (`get_row_and_optional_column`) does `col * 26` in a `u32`. Seven or more letters overflow it, which panics in debug and wraps in release.

**Fix.** Reject `width > 16_384` (Excel's `XFD`) in `stage_sheet` with `WorkbookTooLarge`. Same owner as N1: batch 2b, which already changes `stage_sheet`.

### P2-a: import is about 50% slower in debug

The workbook is the same 50,000 rows by 10 columns, in debug builds. Each figure is from 3 runs.

| | HEAD | recheck1 | now |
|--|--|--|--|
| Upload | 35 ms | 220 ms | **35 ms** |
| Confirm | 2.96 s | 3.11 s | **4.6 s** |

The extra quick-xml pass over each sheet costs about 1.5 s in debug. Release is not measured. If it matters, the 8 KiB `BufReader` around `Tee` and the per-event `Vec` work in `Cells::see` are where to look. Accept it, or measure a release build in 2b.

### P2-b: nothing stops the parser versions from drifting

quick-xml is pinned `=0.41.0`, but calamine is `"0.36.1"` (caret), and `check` mirrors calamine's internals. Today `--locked` and the `=` pin hold them together. Suppose a SEC-10 bump moves calamine onto quick-xml 0.42. Cargo would keep both versions, without warning, and the check would parse with a different quick-xml than calamine.

**Fix.** Pin calamine `=0.36.1` beside the existing "Revisit on a calamine bump" note, and fail the gate when quick-xml appears twice (`cargo tree -d`, or a short test over `Cargo.lock`).

## Bypass attempts (brief item 2)

Each case below puts 64 MiB into row 2, split as in P1-a unless it says otherwise.

| Attempt | Result |
|--|--|
| Namespace prefix: `<x:c><x:is><x:t>` | 422, 38 MB |
| Namespace prefix: `<x:c t="str"><x:v>` | 422 |
| Self-closing tags `<x/><c/><v/><t/>` inside a `t="str"` `<v>`, 512 KiB of text between them | 422 |
| Unclosed `<c>` (`…</t></is>` with no `</c>`) | 422 |
| Nested `<v><v></v>` in a str cell | 422. calamine stops at the first `</v>`; `Cells` counts the rest because it is still in the cell, so it fails closed |
| Nested `<t><t></t>` in `<is>` | 422 |
| **`<f>` swallowing `</c>`; `<si>` or `<is>` outside a cell** | **200: bypass, P1-a** |
| A run across deflate blocks: a 2 MiB single run | 422 on confirm, as in N3. `Runs` keeps its state across `feed`, and `Tee` sees every byte before quick-xml |
| Many elements each just under the cap (N1, numbers only) | `wide_64` (64 inline cells of 1 MiB − 64): 200, 749 MB footprint, recheck1 measured 773 MB. `sstref_2_32`: 200, 529 MB, unchanged |

## Is the stricter counting safe for real workbooks? (brief item 3)

I made workbooks with openpyxl 3.1.5 and xlsxwriter, then round-tripped both through LibreOffice (`soffice --headless --convert-to xlsx`).

**What they hold:**

- 2,000 ordinary rows, with escaped `& < "`.
- Formulas (openpyxl).
- Cells at Excel's 32,767-character limit, all `&` and all `<`.
- 16,383 emoji in one cell.
- `_x0001_`-escaped control characters (xlsxwriter).
- A rich-text string of 300–600 formatted runs.

| File | Largest `<si>` | Largest `<c>` | Comments / PIs in parts | Upload | Confirm |
|--|--|--|--|--|--|
| openpyxl (inline strings) | n/a | 163,882 B | 0 / 0 | 201 | 200 |
| xlsxwriter | 163,851 B | 34 B | 0 / 0 | 201 | 200 |
| LibreOffice from openpyxl | 163,872 B | 66 B | 0 / 0 | 201 | 200 |
| LibreOffice from xlsxwriter | 163,872 B | 42 B | 0 / 0 | 201 | 200 |

- The worst case is 32,767 × `&amp;`, about 160 KiB. That is about 16% of the 1 MiB cap.
- None of the three writers puts a comment or PI inside a part, so counting them costs nothing real. I had no Excel to test with. Numbers was not scripted.

## quick-xml as a direct dependency (brief item 4)

It is sound.

- `cargo tree -i quick-xml` shows one copy, 0.41.0, shared by calamine and quark-core. `cargo tree -d` shows no duplicate quick-xml.
- Features unify. calamine turns on `encoding`, so the check's reader is built with the same features.
- The config in `parse` matches calamine's `xml_reader` (`xlsx/mod.rs:2763-2768`) setting for setting.
- `zip =8.6.0` is also the copy calamine uses.

The only weakness is drift on a future bump, P2-b.

## Gate (brief item 5)

Both commands ran with rustup's toolchain and `CARGO_INCREMENTAL=0`.

- **`docs/loop/gate.sh quick workbook_check oversized_workbook`:** exit 0, `== GATE PASSED`. fmt, clippy and the architecture test pass. 23 filtered tests pass: 21 `workbook_check_*` and 2 `oversized_workbook_*`. The two `oversized_workbook` tests take 10.2 s.
- **`cargo test -p quark-core --locked`:** exit 0. Across 17 test binaries: **534 passed, 0 failed, 17 ignored**. That matches fix2's figures.

## Probe hygiene

- Every server ran in a throwaway `--data-dir` in the scratchpad, deleted afterwards. `pgrep` found no server left running.
- One probe went past the 2 GiB budget in footprint (P1-c, `ZZZZ`), as noted there.
- In the repo I wrote only this report, plus `target/`: the gate, the test run and the dev-server rebuild.
