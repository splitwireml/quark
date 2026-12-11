# SPL-23 batch 2, recheck round 4 (narrow)

Worker: `spl23-b2-recheck4`, a fresh instance of the `spl23-b2-review` role. I read `spl23-b2-recheck3.md`, ledger row L44 and `spl23-b2-fix5.md`. I also read the current `check.rs` head and `open_failed` in `state.rs`, plus calamine 0.36.1's `check_for_password_protected`, `Cfb::new`, `Header::from_reader` and `Sectors::get`/`get_chain`.

**Verdict: `ship`.** No P0 or P1 is left. Fix 5 closes P1-d and P2-c, and the bypasses I tried for the OLE rejection all fail. One P2 is below. It is non-blocking.

**How the probes ran.**

- **Server:** `target/debug/quark-dev-server`, rebuilt from the current tree.
- **Probe:** recheck 3's `run.sh`. It uploads to `/api/nodes/upload`, then confirms `Sheet1`.
- **Watchdog:** it kills the server above **512 MiB** of RSS, half of recheck 3's limit, to keep the footprint well under 2 GiB.
- **Figures:** from `/usr/bin/time -l`.

## 1. The P1-d polyglot probe

| Probe | Upload | Confirm | RSS / footprint |
|--|--|--|--|
| `cfb_fat` (2,231 B) | **422** "Password-protected or legacy (.xls) workbooks aren't supported", 31 ms | 404 (upload not kept) | 17.6 MB / 4.3 MB |
| `cfb_difat` (2,231 B) | **422**, same message, 29 ms | 404 | 17.6 MB / 4.2 MB |

Before fix 5, these were watchdog kills at 1 GiB RSS, with 2.30 GB of footprint. **Peak across every probe in this round: 43 MB RSS.** The watchdog never fired.

## 2. Trying to get around the OLE rejection

**Why the 8-byte check is enough.** calamine's only CFB parse on the xlsx path is `check_for_password_protected` (`xlsx/mod.rs:2935`). Nothing else calls `Cfb`:

- It seeks to offset 0. `Header::from_reader` then needs 512 bytes, with the signature at bytes 0-7, or it returns `Err`.
- calamine discards that `Err` (`if let Ok(cfb)`), so the unbounded DIFAT loop and `get_chain` run only when the signature is at offset 0. That is exactly the case `check` refuses.
- `check` and `Xlsx::new` read the same `BufReader` over the same open file (`workbook.rs:open`). So nothing can change between the check and the read.
- Quark has no `.xls` reader (no `Xls`, no `open_workbook_auto`) and never calls `vba_project`. So an OLE part inside the zip is never parsed as CFB.

| Probe | What it tries | Upload | Confirm | Peak RSS |
|--|--|--|--|--|
| `pre1_fat` | 1 byte (`X`) before the polyglot | 201 | 200, 45-54 ms | 43 MB |
| `pre512_fat` | 512 zero bytes before it | 201 | 200 | 43 MB |
| `prePK_fat` | `PK` before it | 201 | 200 | 43 MB |
| `pre1_difat` | 1 byte before the DIFAT shape | 201 | 200 | 43 MB |
| `inner_vba` | the bare OLE loop as `xl/vbaProject.bin` and `xl/embeddings/oleObject1.bin` | 201 | 200 | 43 MB |
| `inner_poly` | the whole polyglot as `xl/vbaProject.bin` | 201 | 200 | 43 MB |
| `rels_sheet_ole` | `workbook.xml.rels` sheet target → an OLE `.bin` part | 201 | 400 "Unexpected end of xml" | 37 MB |
| `rels_root_ole` | `_rels/.rels` officeDocument target → an OLE part | 400 "File not found 'xl/embeddings/_rels/workbook.xml.rels'" | 404 | 19 MB |
| `rels_sheet_named_ole` | `xl/worksheets/sheet1.xml` is itself an OLE stream | 201 | 400 "Unexpected end of xml" | 37 MB |

- **With a prefix,** calamine's CFB header check fails, so the loop never runs. The zip crate finds the archive past the prefix, and the file opens as the ordinary one-sheet workbook it is. This is benign. Refusing it would need no new rule.
- **An OLE stream named in the rels** is read by calamine's XML reader. It fails fast as malformed XML, a 400. These parts already go through the existing scan.

## 3. P2-c: the `<f>`-swallows-`</c>` mutation at 1,536 cases

I copied recheck 3's scratch crate and synced it to the current sources. `cells.rs`, `runs.rs`, `strings.rs` and `fixtures.rs` were already identical, and I copied the current `check.rs` over. I set the case count to 1,536. The differential test body is otherwise byte-identical to `tests/cells.rs` (I checked with `diff`). Then I applied M1 with recheck 3's `mutate.py`.

- **M1 at 1,536 cases, seed `0x5EC32023`: caught.** The test fails at **case 1150** ("calamine joined 114688 bytes"), in 7.3 s. That matches recheck 3.
- **In the repo:** `tests/cells.rs:340` runs `0..1536`. The unmutated test passes in the gate.

## 4. The diff since recheck 3

The diff covers `check.rs` (the signature check and `WorkbookUnsupported`), `workbook.rs` (the re-export), `state.rs` (`open_failed` maps it to 422), `tests/versions.rs` (the new test) and the case count in `tests/cells.rs`.

- **The read of the first 8 bytes:** `take(8).read_to_end` loops through short reads, and a file under 8 bytes cannot match the signature. `rewind()` runs before `ZipArchive::new`, and `open` rewinds again before calamine. Correct.
- **`is::<WorkbookUnsupported>()`** sees the error unwrapped on both callers, `stage_workbook` and `open_node_engine`. The upload probe returns 422, and the rejected file is deleted (confirm answers 404).
- **The new unit test is a real test.** Without the signature check, `check_workbook` would accept its file, because the zip crate tolerates the 8-byte prefix. So the test would fail. It never calls calamine.

### P2-d (new, non-blocking): no test covers the 422 mapping for `WorkbookUnsupported`

- **The gap:** `workbook_check_rejects_an_ole_signature_before_any_zip_work` tests `check` alone. No test sends an OLE upload through HTTP, or through `open_node_engine`, the way `oversized_workbook_upload_is_422_and_leaves_no_node` and `opening_an_oversized_workbook_node_is_422` do for `WorkbookTooLarge`.
- **Failure scenario:** someone deletes the `else if error.is::<WorkbookUnsupported>()` arm in `open_failed`. An OLE upload then answers 400, "Could not open source: Password-protected or legacy (.xls) workbooks aren't supported", instead of 422. The suite stays green.
- **Impact:** only the status code. The file is still refused before calamine runs, so the safety fix holds.
- **Fix, if wanted:** add the 8-byte signature fixture to the upload loop in `oversized_workbook_upload_is_422_and_leaves_no_node`'s sibling. This can wait for batch 2b.

## Gate

Both runs used rustup's toolchain and `CARGO_INCREMENTAL=0`.

- **`docs/loop/gate.sh quick workbook_check oversized_workbook`:** exit 0, `== GATE PASSED`.
  - fmt, clippy and the architecture tests (11) pass.
  - Filtered tests: **26 `workbook_check_*`** pass in 9.95 s, including the new OLE test and the 1,536-case differential. **3 `oversized_workbook_*`** pass in 9.92 s.
- **`cargo test -p quark-core --locked`:** exit 0. Across 17 test binaries: **540 passed, 0 failed, 17 ignored.** That matches fix 5.

## Probe hygiene

- Every server ran with a throwaway `--data-dir` and was deleted afterwards. `pgrep` found no server left running.
- In the repo I wrote only this report, plus `target/` (the dev-server rebuild, the gate and the test run).
- I deleted the scratch probe files and the scratch crate, its `target/` included.
