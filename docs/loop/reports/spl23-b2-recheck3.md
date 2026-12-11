# SPL-23 batch 2, recheck round 3

Worker: `spl23-b2-recheck3`, a fresh instance of the `spl23-b2-review` role. I read `spl23-b2-recheck2.md`, ledger rows L42 and L43, `spl23-b2-fix3.md` and `spl23-b2-fix4.md`. I also read the current `check.rs`, `runs.rs`, `cells.rs` and `strings.rs`, and the calamine 0.36.1 and quick-xml 0.41.0 code they mirror.

**Verdict: `fix`.** It is one finding, and it is not in the XML scan. The batch's own fixes hold:

- **P1-a:** all four desync probes now answer 422.
- **P1-b:** the `uniqueCount` abort is now a 422 on upload.
- **P2-b:** the pins are in place and tested.
- **L43:** the `workbook.xml` limit holds.
- **Bounded search:** I found no new way to throw the scan out of step with calamine's XML readers.

**The new finding, P1-d, is outside the XML scan.** Before calamine opens the zip, it parses the raw file as an OLE compound file. A 2.2 KB upload that is both an OLE file and a zip sends that parser into an endless loop whose memory never stops growing. The check never sees it, because it runs before any part is read. It predates this diff, as P1-b did. The fix is a few lines and does not touch the scan. If you rule it into batch 2b instead, the verdict for batch 2 becomes `ship`.

**How the probes ran.**

- **Server:** `target/debug/quark-dev-server`, rebuilt from the current tree before probing.
- **Probe:** each one uploads a file to `/api/nodes/upload`, then confirms `Sheet1`.
- **Figures:** from `/usr/bin/time -l`. RSS is the maximum resident set size. Footprint is macOS's "peak memory".
- **Watchdog:** it killed the server above 2 GiB of RSS, or above 1 GiB for the P1-d probes.
- **Files:** the recheck-2 probe files were reused unchanged. The new scripts are in `/private/tmp/claude-501/s/266790227075/scratchpad/probe/`.

## Status of the earlier findings

| Finding | Status | Evidence |
|--|--|--|
| P1-a `desync_f` (64 MiB, 67 KB file) | **fixed** | upload 201, confirm **422** in 51 ms, 37.7 MB RSS / 9.8 MB footprint. Before: 200, 782 MB / 751 MB |
| P1-a `desync_si` (64 MiB) | **fixed** | 201, then **422** in 48 ms, 37.5 MB / 9.7 MB |
| P1-a `desync_is` (64 MiB) | **fixed** | 201, then **422** in 47 ms, 37.5 MB / 9.7 MB |
| P1-a `desync_d` (64 MiB) | **fixed** | 201, then **422** in 47 ms, 37.7 MB / 9.9 MB |
| P1-a `desync_si` (16 MiB) | **fixed** | 201, then **422**, 37.6 MB / 9.8 MB |
| P1-b `uniqueCount="288230376151711744"` (1,502 B) | **fixed** | upload **422** in 29 ms, 18.8 MB. No abort. Before: `exit=134` |
| P1-b `uniqueCount="1000000000000"` | **fixed** | upload 422, 18.7 MB |
| P2-b version drift | **fixed** | `calamine = "=0.36.1"` in `Cargo.toml`. `cargo tree -p quark-core -i quick-xml` shows one quick-xml 0.41.0, shared by calamine and quark-core. `workbook_check_parses_with_the_quick_xml_calamine_uses` passes |
| L43 `workbook.xml` limit | **fixed** | One `definedName` of 64 MiB split by comments (67 KB file): upload **422** in 199 ms, 19.5 MB. At 15 MiB, under the 16 MiB limit: 201 then 200, 79 MB / 47 MB, as intended |
| Control: 2 MiB single cell | holds | 201, then 422 |
| Control: 50,000 rows × 10 | holds | 201 in 34 ms, then 200 in 4.9 s, 89 MB / 57 MB (P2-a, accepted) |
| N1, P1-c, SEC-18 | out of scope (batch 2b) | not rerun |
| P2-a | accepted (L42) | confirm takes 4.9 s, in line with recheck 2's 4.6 s |

## New findings

### P1-d (new, predates this diff): an OLE/zip polyglot makes calamine's OLE parser use unbounded memory

`Xlsx::new` first calls `check_for_password_protected` (calamine `xlsx/mod.rs:2542`). That runs `Cfb::new` over the raw file, before the zip is opened. The check passes such a file, because the file is also a valid zip.

`Cfb::new` (`cfb.rs:105-162`) has two loops that never end when the sector chain points back to itself:

- **The DIFAT loop** (lines 114-118, marked `//TODO: check if in infinite loop`). Each pass appends one 128-entry sector and pops one entry. So the `difat` Vec grows by 508 bytes a pass, forever.
- **`get_chain`** for the directory chain (line 130, with `len = usize::MAX`). It follows `fats[id]`, so with `fats[0] = 0` it appends 512 bytes a pass, forever.

**The file.** It is 512 bytes of OLE header, one 512-byte sector that points back to itself, then an ordinary deflated one-sheet workbook. The zip's central directory holds absolute offsets, so `ZipArchive::new` in `check` accepts it. The generator is `probe/cfb.py`.

| Probe | File | Upload | RSS / footprint |
|--|--|--|--|
| `cfb_difat`: DIFAT chain 0 → 0 | 2,231 B | no answer: **watchdog kill at 1 GiB RSS after 14 s** | 1.08 GB / **2.30 GB** |
| `cfb_fat`: FAT entry 0 → 0, directory starts at sector 0 | 2,231 B | no answer: **watchdog kill at 1 GiB RSS after 0.22 s** | 1.14 GB / 1.13 GB |

- **When it fires:** on upload, from `sheet_names` → `open` → `Xlsx::new`. No confirm is needed. Without the watchdog it runs until the process or the machine runs out of memory.
- **Probe budget:** `cfb_difat` went past the 2 GiB budget in footprint (2.30 GB), with compressed memory. The watchdog only polls RSS, and its limit was already lowered to 1 GiB. I ran each probe once. Nothing was left running.
- **This is not a scan desync.** No XML is involved, so the L42 stopping rule doesn't strictly apply. It is a calamine read path that runs before the check's coverage starts.

**Fix.** In `check`, before `ZipArchive::new`, read the first 8 bytes. If they are the OLE signature `D0 CF 11 E0 A1 B1 1A E1`, reject with `WorkbookTooLarge`.

- **No real file is lost.** A real `.xlsx` starts with `PK`, and an encrypted `.xlsx` (an OLE file with no zip) already fails `ZipArchive::new`.
- **Regression test:** `probe/cfb.py`'s `fat` shape, asserted through `check_workbook` only. Never let calamine open it in a test.
- **Revisit on a calamine bump (SEC-10).** This sits beside the other "what calamine reads before the check" rules.

### P2-c (new, in this diff): at 384 cases, the differential test misses the `<f>`-swallows-`</c>` class

Brief item 3. I copied `check.rs`, `cells.rs`, `runs.rs`, `strings.rs`, `fixtures.rs` and the two tests from `tests/cells.rs` into a scratch crate outside the repo. That copy is at `/private/tmp/claude-501/s/266790227075/scratchpad/mut/`, with the same pins. I then put back each recheck-2 gap as a mutation:

| Mutation | Recheck-2 probes it brings back | Differential (384 cases, seed `0x5EC32023`) | `DESYNCS` probe test |
|--|--|--|--|
| M1: `</c>` closes the cell inside an open `<f>` or `<v>` | `desync_f`, `desync_d` | **passes: misses it** | fails: catches it |
| M2: `<si>`/`<is>` outside a cell opens a string that blocks `<c>` | `desync_si`, `desync_is` | fails at case 186: catches it | catches it |
| M3: `<f>` treated as an unknown child | (fix3's mutation) | fails at case 165 | catches it |
| M4: phonetic flag ignored | (fix3's mutation) | **passes: misses it** | catches it |

- **On its own, the differential would have caught two of the four recheck-2 probes.** It catches the stray-string pair and misses the `<f>` pair. The hand-written `DESYNCS` list catches all four, so the suite as a whole is red on every one. This matches fix3's own mutation table.
- **More cases close the gap.** Under M1, 1,536 cases catch it on all three seeds I tried (`0x5EC32023` at case 1150, `0x12345678` at 193, `0xDEADBEEF` at 978). In the scratch crate, 1,000 cases take about 6.5 s in debug.
- **Fix:** raise the case count to 1,536, about 10 s. Or bias the generator, for example by making `</c>` a likelier stray inside `<f>` and `<v>`. This is not blocking: `DESYNCS` covers the known shapes. But the test exists to find the unknown ones.

## Bounded search for new desyncs (brief item 2)

About 30 minutes, then I stopped. **Nothing found in the XML scan.**

| Where | What I compared | Result |
|--|--|--|
| `Runs` vs quick-xml event bounds | `PiParser` is fed from the `?`, so `<?>` ends at once, as `Pi(true)` does. A comment ends at the first `>` after `--` once the event is past 6 bytes, matching `len >= 7`. `BangType::new` takes `<!-` without a second `-`, and `Runs` does too. CDATA ends at the first `]]>` after `<![`. `<!d`/`<!D` are rejected by `Runs`. `read_ref` stops at `;`, `&` or `<`, so a reference never crosses a point where `Runs` resets | in step |
| `Sheet` vs `XlsxCellReader::new`/`next_cell`/`read_value` | Local-name matching on `sheetData`, `c`, `is`, `v` and `f`. Exact-name end tags. Any other child stops calamine with an error, and `Done`. For the `n`/`s`/`b`/`e` `<v>`, a first event that is a start tag of the same name, followed by `read_to_end_into`, ends at the first end tag, and the check refuses it. Every error path in calamine propagates out of `stage_sheet` | in step |
| `Text` vs `read_string_with_bufs` | Arm order (`r`, `rPh`, closing tag, `t`), nested `rPh`, exact names for `</t>`. `text_buf` is never cleared inside `<t>`, so tags count there, and the check counts them | in step |
| `uniqueCount` vs calamine's `RawAttrIter` | calamine's key is the bytes before `=`, trimmed, matched exactly. So every key calamine reads appears literally, and the check sees it. The value is read up to the matching quote, the same on both sides. A non-digit value is skipped by calamine's `atoi` and rejected by the check, so it fails closed | in step |
| Sheet discovery | Target forms: `\`, a trailing space, `#`, `..`, two entries with the same name in different case. The check matches by basename, which covers every entry calamine can resolve | in step |
| The differential test, scaled up | The unmutated code against 4 seeds × 4,096 soups (16,384 cases, about 27 s per seed). Every case the check accepted had all of calamine's values within the cap | holds |

One calamine path outside the XML readers did turn up: P1-d above.

**Note, not a finding:** the `uniqueCount` ceiling (`part / 5`, about 53.7 M) still lets calamine `reserve` about 1.3 GB of `Vec<String>`. That is virtual and lazily committed, and it did not show in RSS or footprint. It is no longer an abort.

## Gate (brief item 4)

Both runs used rustup's toolchain and `CARGO_INCREMENTAL=0`.

- **`docs/loop/gate.sh quick workbook_check oversized_workbook`:** exit 0, `== GATE PASSED`.
  - fmt, clippy and the architecture tests pass.
  - Filtered tests: **25 `workbook_check_*`** pass in 2.5 s, and **3 `oversized_workbook_*`** pass in 10.1 s.
- **`cargo test -p quark-core --locked`:** exit 0. Across 17 test binaries: **539 passed, 0 failed, 17 ignored.** That is fix3's 538 plus fix4's `oversized_workbook_xml_is_rejected`.

## Probe hygiene

- Every server ran with a throwaway `--data-dir` in the scratchpad, deleted afterwards. `pgrep` found no server left running.
- Over budget: one probe, `cfb_difat`, reached 2.30 GB of footprint, as noted under P1-d. Every other probe stayed under 100 MB.
- In the repo I wrote only this report, plus `target/` (the dev-server rebuild, the gate and the test run).
- The scratch crate's own `target/` is deleted.
