# SPL-23 batch 2, XLSX inflation budget: review

Worker: `spl23-b2-review2` (Claude, per L38). Scope: the uncommitted diff outside `docs/`. I read calamine 0.36.1's `xlsx/mod.rs`, `xlsx/cells_reader.rs` and `utils.rs`, the check, its wiring, and both earlier reports. I ran probes against the current `target/debug/quark-dev-server`, which was built 10 s after the last edit to `workbook.rs`. Each probe uploads a crafted file to `/api/nodes/upload` and, where noted, confirms `Sheet1` through `/confirm`. Peak memory comes from `/usr/bin/time -l`.

**Verdict: `fix`.** One P0 and one P1. The budget is correct for the layout it assumes, but the attacker chooses the layout. The same 307 KB file the check rejects gets through once its parts are moved under `xl/worksheets/`.

## Gate

Both commands exit 0, with rustup's toolchain and `CARGO_INCREMENTAL=0`.

- `docs/loop/gate.sh quick workbook_check oversized_workbook`: `== GATE PASSED`. 7 `workbook_check` tests pass, and so does `oversized_workbook_upload_is_422_and_leaves_no_node`.
- `cargo test -p quark-core --locked`: 469 unit tests pass. All the integration binaries pass, with 17 ignored as before. 0 failed.

## Findings

### P0. Lead (a) holds: `_rels/.rels` can move every part calamine loads whole under the exempt `xl/worksheets/` prefix

**Mechanism.** calamine does not use fixed paths. `read_package_relationships` (`xlsx/mod.rs:286-337`) sets `xl_path` to the directory of the `officeDocument` target in `_rels/.rels`. It then reads `{xl_path}sharedStrings.xml`, `{xl_path}styles.xml`, `{xl_path}_rels/workbook.xml.rels` and `{xl_path}workbook.xml` (`:340`, `:386`, `:550`, `:444`). The check exempts any entry whose name starts with `xl/worksheets/` (`workbook.rs:113`). With `Target="xl/worksheets/workbook.xml"`, all four parts sit under the exempt prefix, so nothing calamine loads whole is counted.

The lead's wording is slightly off. `workbook.xml.rels` cannot relocate shared strings, because calamine always derives that path from `xl_path`. The package relationships can relocate them, and the effect is the same.

**Probe.** The script is `/private/tmp/claude-501/s/984963528113/scratchpad/probe/gen.py`. Both files hold the same one-sheet workbook with a 300 MiB first shared string, and differ only in the folder:

| File | Size | Parts under | Upload | Peak RSS |
|--|--|--|--|--|
| `sst_xl.xlsx` | 307,205 B | `xl/` | 422 in 1.05 s | 19 MB |
| `sst_ws.xlsx` | 307,299 B | `xl/worksheets/` | **201** in 3.8 s | **852 MB** (footprint 951 MB) |
| `sst_ws.xlsx`, then confirm | | | 201, then 200 | **1.23 GB** |

That reproduces SEC-3 exactly, so the batch does not close it. Like the original, it scales with the file: a 3 MB file gives about 3 GiB of shared strings and roughly 9 GiB of memory.

**Fix.** Budget by what calamine reads, not by the worksheet folder. The smallest sound rule budgets every entry whose name, normalized the way calamine does it, has a basename in this set: `.rels`, `workbook.xml.rels`, `workbook.xml`, `sharedstrings.xml` or `styles.xml`. The directory doesn't matter. calamine normalizes in `utils.rs:167-180`: it turns `\` into `/` and lowercases ASCII, so its path lookup is case- and slash-insensitive.

- Take the basename after that normalization. Otherwise a name like `xl/worksheets/sub\sharedStrings.xml` passes as `sub\sharedStrings.xml` while calamine still finds it.
- The rule also ends P2-a below.
- Add a test with the relocated layout: `_rels/.rels` pointing at `xl/worksheets/workbook.xml` and padded `xl/worksheets/sharedStrings.xml`. It must fail the check. Today it passes.
- Note in the code that a calamine bump (SEC-10), or turning on its `picture` feature, which reads `xl/media` whole, means revisiting the set.

### P1. Lead (b) holds: worksheets do not stream at the level the exemption assumes, so the import path is unbounded

calamine streams across cells, but each XML event is buffered whole. `XlsxCellReader::next_cell` calls `read_event_into` (`cells_reader.rs:257-300`), which collects one complete text node, tag or comment in a `Vec`. The value is then copied into a `String`. Quark copies it again: `get_value().clone()` in `Rows`, `cell_text`, the DuckDB appender, and the typed cache. The check never inflates `xl/worksheets/*`. So a single cell inflates without limit, on every path that imports a sheet: confirm, opening a node, cache rebuilds and workspace mounts. Staging an upload is not affected, because `sheet_names` never opens a sheet.

All the sheets below are a single `<c t="inlineStr">` cell, in the normal `xl/worksheets/sheet1.xml`. Uploads answer 201 in under 20 ms. A watchdog killed the server above 1.2 GiB of RSS.

| Cell | File | Confirm | Peak RSS | Memory per inflated byte |
|--|--|--|--|--|
| Data cell in row 2, 16 MiB | 17,823 B | 200 in 0.5 s | 211 MB | about 12 |
| Data cell in row 2, 64 MiB | 66,744 B | 200 in 1.9 s | 713 MB | about 10.6 |
| Data cell in row 2, 128 MiB | 131,973 B | killed | >1.38 GB | about 10 or more |
| **Header cell** in row 1, 4 MiB | **5,566 B** | 200 in 2.6 s | **965 MB** (footprint 1.14 GB) | **about 230** |
| Header cell in row 1, 8 MiB | 9,650 B | killed | >1.3 GB | |

The header case is worse because a row-1 string becomes a column name. `sample` during the confirm shows the time in DuckDB's binder hashing and comparing parsed expressions: `ParsedExpression::Hash`, `StringUtil::CIHash`, `BindContext::CreateColumnReference`. The multi-megabyte identifier is re-hashed across the generated SQL. By extrapolation, a 3 MB file holds a 3 GiB data cell, about 30 GiB of memory. A header cell does the same from tens of KB.

**Fix options**, for the orchestrator to rule on: this batch or a new SEC item.

- In the same inflation pass, stream each worksheet through a byte scanner that rejects any run longer than a cap between `<` and `>`, or between `>` and `<`. That run bounds every quick-xml event: text, tag, comment and CDATA. Excel caps a cell at 32,767 characters, so a cap of about 1 MiB rejects nothing real.
  - Cost: one extra inflation pass over the worksheets on import.
  - This bounds calamine. It does not bound the header blow-up on its own: about 230 times a 1 MiB cap is still about 230 MB for each header cell.
- So also cap header names in `header_names`, for example at 255 bytes, and fall back to the column letter past the cap. Python parity for over-long headers needs a ruling.

### P2-a. Media and embedded objects are inflated and counted, though calamine never reads them

The check inflates every part outside `xl/worksheets/`, including `xl/media/*` and `xl/embeddings/*`. calamine 0.36.1 never reads either without the `picture` feature, and Quark doesn't enable it.

- A legitimate workbook with one embedded object over 256 MiB now gets 422. So does one with over 1 GiB of media.
- Every open pays to inflate those parts.

The positive list in the P0 fix removes both problems.

### P2-b. Check-then-reopen (time of check to time of use)

`check_workbook` opens the path, closes it, and then `open` opens it again for calamine (`workbook.rs:224-227`). Anything that can rewrite the file in between gets past the check. The files are in Quark's own uploads folder, so this takes local write access as the user, which is outside T1. It's cheap to close anyway: open the `File` once, check through `&mut BufReader<File>`, `seek(Start(0))`, and hand the same reader to `Xlsx::new`.

### P2-c. Over budget answers 400, not 422, after staging

Only `stage_workbook` maps `WorkbookTooLarge` to 422. On confirm, opening a node and cache rebuilds, the error goes through `open_node_engine`, which calls `cannot_open` (`sources.rs:23`). That gives 400 "Could not open source: Workbook is too large to open". It can happen only when the file changed after staging, or when a registry entry predates the budget. This is a consistency nit: map the typed error in `open_node_engine` too, or accept it and note it in the ledger.

### Pre-existing, outside this diff: a wide sparse row exhausts memory with no compression at all

A 1.4 KB sheet with two numeric cells, `A1` and `<col>1`, makes `stage_sheet` declare a column for every index in between. A probe of `A1` + `ALL1` also exceeded the cap and was killed.

| Last column | Columns | Confirm | Peak RSS |
|--|--|--|--|
| `CV` | 100 | 200 | 982 MB |
| `GR` | 200 | killed | >1.4 GB |
| `XFD` (Excel's last) | 16,384 | killed in 0.9 s | >1.29 GB |

calamine doesn't cap columns at `XFD`, and parsing seven or more letters overflows a `u32`. Debug builds panic, release builds wrap. This isn't inflation and isn't SEC-3, so it doesn't block this batch. It is the same T1 outcome, though, and 1 GB for 100 columns suggests that an ordinary wide workbook is also expensive. **I recommend a new SEC item**, or SPL-24, to cap the width at 16,384 and profile per-column memory in the typed cache.

## Checked and sound

- **Call sites.** `rg 'Xlsx::new|ZipArchive|calamine::'` finds one production `Xlsx::new` (`workbook.rs:227`), behind `check_workbook`. Every path goes through `open`: upload staging on both routes, confirm, opening a node, cache rebuilds, workspace mounts and sheet attach. Attach accepts only `.duckdb` and `.db`. The other calamine uses are test-only readers of exports.
- **Duplicate names.** Python's `zipfile` can write two `xl/sharedStrings.xml` entries. zip 8.6 keeps the last one in its index. `by_index`, which the check uses, and `by_name`, which calamine uses, see the same entry, and the other is never inflated by either.
  - Small then big: 422.
  - Big then small: 201 at 20 MB, with the big entry never read.
- **Path tricks.** Case variants such as `XL/Worksheets/…` and backslash names never match the case-sensitive exempt prefix, so they are budgeted, which fails closed. A sheet outside `xl/worksheets/`, for example `xl/sheet1.xml`, is also budgeted: my first cell probe got 422 that way. `..` names don't matter, because calamine resolves names by exact key after normalization, not by filesystem path. The real path bypass is the relocation in the P0.
- **Sizes and ZIP structure.** The check counts bytes actually inflated through `take(remaining + 1)`. Declared sizes, data descriptors and mismatched local headers cannot change the count, because the check and calamine read through the same zip 8.6 parser (`zip = "=8.6.0"`, `deflate`, the same features calamine enables), so they see the same entries and bytes. ZIP64 works: the probes used `force_zip64`. Multi-disk and encrypted entries are errors and give 400. Stored entries are counted the same way.
- **Boundary arithmetic.** `remaining = min(part, total_left)`; `count <= remaining <= total_left`, so `total_left -= count` cannot underflow; `saturating_add` covers `u64::MAX`. Exact fit passes and one byte over fails; the new test pins both.
- **422 and cleanup.** `stage_workbook` removes the upload before mapping. `error.is::<WorkbookTooLarge>()` holds, because `open` returns the typed error with no context wrapped around it. The route test checks that no source, no stage and no file is left.

## Cost

- **Normal workbook.** The code worker measured 2.2 ms for the check against 30 ms for calamine's open, on a 1,001 × 10 workbook in a debug build, about 10% overhead. I didn't re-run it.
- **Large shared strings,** in a debug build:
  - The check inflates about 290 MiB/s: it rejected 256 MiB + 1 in 1.05 s.
  - calamine took 3.8 s on the 300 MiB relocated table.
  - So the check adds roughly 25 to 30% to an open dominated by shared strings, once for each `open`. That means once at staging and once per imported sheet.
  - Acceptable. If imports of many sheets get slow, check once per `import_workbook` instead.

## Probe hygiene

- Every probe ran in the scratchpad, against throwaway `--data-dir` folders that were deleted afterwards.
- No repo file except this report was written. The gate wrote only `target/`.
- **I exceeded the 2 GiB cap.** The first two cell probes had a 1.9 GiB RSS watchdog polling every 0.1 s, which was too slow:
  - the 256 MiB cell reached 2.09 GB RSS and a 2.43 GB footprint;
  - the 64 MiB header cell reached a 6.36 GB footprint.
- I then lowered the watchdog to 1.2 GiB polling every 20 ms. RSS then stayed near 1.4 GB, but footprint still overshot on the wide `A1` + `ALL1` probe: 11.0 GB. That's when I stopped the wide probes.
- The machine recovered each time, and each server was killed.
