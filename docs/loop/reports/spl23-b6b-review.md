# SPL-23 b6b review (security): calamine 0.39, quick-xml 0.42, zip 9.9

**Verdict: `ship`.** The upgrade holds:
- Every probe on the three new parse paths got the 422 or stayed bounded. The worst footprint I could build was 1.76 GiB, against the 2.5 GiB watchdog.
- The batch 2 and 2b attack set gives the same answers and footprints as in the b2b reports.
- `cargo audit --deny warnings` passes. All 7 remaining ignores are for zip 6.0.0, which nothing reaches at runtime on any target.

**One older P1 needs a ruling (N1).** The diff didn't cause it, but I found it during this review. quick-xml keeps the name of every open tag, even with `check_end_names = false`. A sheet has no size limit, so a 2.6 MB upload holding a deeply nested sheet pushed the server past 2.5 GiB on confirm. The fix is a few lines in `check.rs` (a depth cap), so it could join this batch or go to a SEC-3 follow-up.

There are also 3 P2s.

## Findings

### N1 (P1, older issue, not added by this diff): deep nesting in a sheet grows without limit, during the check itself

- **Where:** `check.rs` `parse`, and quick-xml 0.42 `reader/state.rs:337-353`. quick-xml always pushes each start tag's name onto `opened_buffer` and `opened_starts`. Its comment (#514) says it does this even when `check_end_names == false`.
  - Each unclosed `<a>` keeps 1 byte of name plus an 8-byte index.
  - The whole-part loop caps every whole part at 256 MiB.
  - A sheet has no size cap. The check scans each named sheet to EOF, and calamine stops at `</sheetData>`, but the check doesn't.
- **Failure scenario** (debug `quark-dev-server`, upload then confirm):
  - **The sheet:** a normal `<sheetData>` with one cell, followed by `<a>` repeated for 2.6 GiB. Deflated, the upload is 2,651,509 bytes.
  - **Upload:** 201, because sheet names don't open sheets.
  - **Confirm:** no response. The watchdog killed the server at 2.50 GiB footprint.
  - **At 1.2 GiB of nesting:** 200, with a 1.25 GiB peak. Growth is linear, at about 1 byte of footprint per input byte.
- **This diff didn't add it:** quick-xml 0.41 has the same `#514` push (`state.rs:343-346`), and the check's sheet scan hasn't changed since b2.
- **The same pattern in a whole part stays bounded:** 240 MiB of nesting in `theme1.xml` peaked at 0.43 GiB.
- **Fix:** in `parse`, keep a depth counter. A `Start` adds 1 and an `End` subtracts 1; with `expand_empty_elements`, an empty element gives both. Fail with `WorkbookTooLarge` once depth passes a fixed cap, for example 1,000. That's far above any real part: a worksheet nests about 7 deep. The check parses each part before calamine does, so its own quick-xml stack stops there too. Add a test that a 1,001-deep sheet is refused.

### P2-a: the zip ignores cover every zip version, and no test pins the lockfile

- **What happens:** `.cargo/audit.toml` ignores the 7 IDs by advisory, for the whole crate.
  - `test_cargo_audit_no_longer_ignores_the_calamine_and_zip_advisories` checks only that each ignore line has its comment.
  - `test_core_dependency_is_at_the_fixed_version[zip]` checks only quark-core's own `zip = "=9.9.0"`.
- **Failure scenario:** a future dependency pulls zip 8.x into the runtime graph, as a second `name = "zip"` entry in `Cargo.lock`. `cargo audit --deny warnings` stays green, because RUSTSEC-2026-0367 to 0548 are ignored for every zip, and no test fails.
- **Fix:** a lockfile test with two checks:
  - every `zip` in `Cargo.lock` is either 6.0.0 or at least 9.0.5;
  - `cargo tree -e normal --target all -i zip@6.0.0` prints nothing (or the equivalent check on `Cargo.lock`).
  That keeps L67's exception as narrow as the ledger intends.

### P2-b: the `.rels` pre-pass reads outside the 1 GiB total budget

- **What happens:** the new `parts.rs` `workbook_parts` inflates and parses every entry named `.rels`, up to 1 MiB each, before the whole-part loop. Only that loop charges `total_left`.
- **Failure scenario:** a 3.7 MB upload holds 3,000 entries named `x{i}/_rels/.rels`, each 1 MiB of whitespace.
  - Upload: 422, as it should be.
  - But the check first inflated and parsed about 2.9 GiB: **49 s in debug**, and only then did the main loop reject at 1 GiB.
  - Memory stays flat (0.01 GiB).
  - It scales linearly: 30,000 entries is about a 37 MB upload and roughly 8 minutes of CPU.
- **It's in the same class as a large sheet** (sheets have no size cap), so this is P2, not P1. But it moves the cost to upload, and it's new in this diff.
- **Fix:** charge the pre-pass against the same total, by passing `total_left` into `workbook_parts`. Or cap the pre-pass at a few MiB across all `.rels`, since a real package has a handful of rels parts of a few KiB each.

### P2-c: the styles bound leaves out the built-in format strings; footprint is about 1.8 × the bound

- **What happens:** `styles.rs` counts `<numFmt>` tag length. calamine also allocates a `String` for each `<xf>` whose `numFmtId` is built-in or unknown (`builtin_format_code_by_id(id).to_string()` or `"General"`), even when the part has no `<numFmt>`. That's about 16 to 32 bytes per `<xf>` that isn't counted.
- **Measured:** 1.6 M `<xf numFmtId="22"/>` peaked at 0.47 GiB, the same as 1.6 M bare `<xf/>`. So the effect is negligible.
- **Separately:** the bound is 256 MiB, but `Vec<Style>` growth roughly doubles it in footprint (0.47 GiB just under the bound).
- **Fix:** none needed, just a doc line. Optionally, add a constant 32 to `each`.

## Probes

### Setup

- **Server:** debug `target/debug/quark-dev-server`, built from this tree (`cargo build -p quark-core --bin quark-dev-server --locked`, up to date), with fresh data and cache directories for each run.
- **Requests:** `POST /api/nodes/upload`, then `POST /api/nodes/upload/{id}/confirm`.
- **Measurement:**
  - The server ran under `/usr/bin/time -l`.
  - A watchdog polled `footprint -p <pid> -f bytes` every 0.2 s and killed the server above 2,684,354,560 bytes.
  - "Peak" in the tables is the `peak memory footprint` line from `time -l`.
- **Inputs:** I generated every input myself, with Python `zipfile` and raw entry names.

### 1. The three new calamine 0.39 parse paths

**Workbook part named by `_rels/.rels`.** Every sheet below holds one 2 MiB inline cell, which the run cap must catch.

| Probe | Upload | Confirm | Peak |
|--|--|--|--|
| baseline, standard layout, small cell | 201 | 200 | 0.01 GiB |
| baseline, 2 MiB cell | 201 | **422** | 0.01 |
| relocated: `custom/book.xml`, `custom/_rels/book.xml.rels`, sheet `custom/s/a.xml` | 201 | **422** | 0.01 |
| `../evil/book.xml` (entries named with `../`) | 201 | **422** | 0.01 |
| absolute `/abs/book.xml` | 201 | **422** | 0.01 |
| `Target="custom&#47;book.xml"` (entity-escaped `/`) | 201 | **422** | 0.01 |
| `Target="custom\book.xml"`: calamine's `xl_path` is empty, and the rels are at `_rels/custom/book.xml.rels` | 201 | **422** | 0.01 |
| `Target="custom/"` (empty name, so calamine keeps `workbook.xml`) | 201 | **422** | 0.01 |
| attributes out of order, single quotes | 201 | **422** | 0.01 |
| workbook part inside `xl/worksheets/` (`xl/worksheets/sheet1.xml` is the book, `big.xml` its sheet) | 201 | **422** | 0.01 |
| missing `_rels/.rels` | **400** "File not found '_rels/.rels'" | — | 0.00 |
| duplicate `_rels/.rels`, exact name | **400**: zip 9 refuses duplicate names in the central directory | — | 0.00 |
| duplicate as `_RELS\.RELS` (the same after calamine normalizes it, and the last one wins), pointing at a relocated book | 201 | **422** | 0.01 |
| relocated book with a 20 MiB `definedName` joined from small events | **422** (16 MiB `WORKBOOK` cap) | — | 0.00 |

I also checked calamine 0.39's `get_attrs!`/`RawAttrIter` against the check's `tag.attributes()` in the `.rels` reader:
- **Duplicate attributes:** quick-xml rejects them, so the check fails closed.
- **A key with no `=`:** rejected by quick-xml, so the check fails closed.
- **Otherwise:** the check takes the basename of every attribute value, a superset of calamine's `Type`/`Target`.
- **Targets:** calamine 0.39's `read_relationships` doesn't decode sheet targets, and `add_targets` treats any `&` as unclear.

**`theme1.xml`:**

| Probe | Upload | Confirm | Peak |
|--|--|--|--|
| 300 MiB of small elements | **422** (part budget) | — | 0.01 GiB |
| 240 MiB of `<a:dk1><a:srgbClr/></a:dk1>` in `clrScheme` (calamine's `Vec<Color>`) | 201 | 200 | 0.06 |
| 240 MiB of unclosed `<a>` nesting | 201 | 200 | 0.43 (see N1) |
| 240 MiB of nesting with a namespace declaration on each element | 201 | 200 | 0.22 |
| DTD with nested entities plus 1 M `&c;` references | **422** | — | 0.00 |

quick-xml doesn't expand custom entities, so the entity references can't amplify.

**A full `Style` per `<xf>`.** I tried two shapes of `styles.xml` for the worst footprint:
- many bare `<xf>` entries, where `Vec<Style>` dominates;
- a few `<xf>` entries that share a font name and a `numFmt` code just under the 1 MiB run cap, where the cloned strings dominate.

| Probe | Upload | Confirm | Peak |
|--|--|--|--|
| 1.0 M / 1.2 M / 1.4 M / 1.6 M bare `<xf/>` | 201 | 200 | 0.30 / 0.35 / 0.41 / **0.47 GiB** |
| 1.7 M / 1.8 M / 1.9 M / 2.0 M bare `<xf/>` | **422** | — | 0.00 |
| 1.6 M `<xf numFmtId="22"/>` (built-in code, P2-c) | 201 | 200 | 0.47 |
| 100 / 120 / 127 `<xf>` × (1 MiB name + 1 MiB code) | 201 | 200 | 0.21 / 0.25 / 0.27 |
| 130 / 140 of the same | **422** | — | 0.01 |

The cutoffs match the formula: bare `<xf>` entries cost about 163 bytes each, and the long case cuts off at 128 × 2 MiB.

**Worst combined case.** Each row stacks the styles above with an import just under the 256 MiB cell-text budget (b2b's shape: one 1 MiB − 64 B shared string referenced by 8 × 32 cells).

| Probe | Confirm | Peak |
|--|--|--|
| 1.6 M `<xf>` + 256 MiB − 16 KiB of cell text | 200 | **1.76 GiB** |
| 15 M tiny shared strings + cell text, no styles (older shape) | 200 | 1.58 |
| 1.6 M `<xf>` + 15 M tiny shared strings + cell text | 200 | 1.28 (RSS 1.77) |
| 15 M tiny shared strings alone | 200 | 0.80 |

### 2. calamine 0.36.1 → 0.39.0: the fourth path

I diffed `src/xlsx/{mod.rs,cells_reader.rs}`, `attrs.rs`, `utils.rs` and `style.rs` myself, and followed `Xlsx::new`, `sheet_names` and `worksheet_cells_reader`/`next_cell`.

- **The fourth path: `t="e"` now goes through the joined path.** In 0.36, `read_value` read an error `<v>` from a single `Text` event. In 0.39, `Some("e")` dropped out of the raw arm, so error values are joined from every `Text`/`GeneralRef` event into `bufs.value`. They're then copied again into `CellErrorType::Other(v.to_string())`.
  - **Covered already:** `cells.rs` counts every byte inside any `<v>`/`<f>`, whatever the type.
  - **Probe:** a `t="e"` value of 300k `#&amp;` (1.8 MB of small events) got **422**, and a short `#X&amp;Y` error imports with 200. The code report mentions the type change but not that it's a new join; no change needed.
- **Not reachable, or unchanged:**
  - `next_cell_with_style_id`, `next_style_id`, `worksheet_style` and the array-formula `HashMap`/`Vec`: Quark calls `next_cell` only.
  - `sh_type` (one tag name, within the run cap).
  - `Some("str")` `_xHHHH_` decoding (it only shrinks).
  - `read_string_with_bufs`: diffed, and only the str API changed.
  - `ZipPathCache`: 0.36 already had a name `HashMap`.
  - The `picture` feature is off.
- **CFB:** cfb 0.16's `CompoundFile::open` seeks to 0 and checks the magic number before anything else (`header.rs:58`). The check's OLE-signature reject runs first, so cfb sees no OLE input.
- **zip 9.9 central directory:** `number_of_files` is bounded by `directory_size / 46` and by the zip64 EOCD position check (`find_central_directory.rs`, `try_candidate`). A small file can't declare a huge directory.

### 3. Regressions (batch 2 and 2b set)

| Probe | Upload | Confirm | Peak | b2b |
|--|--|--|--|--|
| 1 sheet, 256 MiB − 16 KiB of cell text | 201 | 200 | 1.32 GiB | 1.32 |
| 1 sheet, just over | 201 | **422** (cell-text message) | 0.98 | 0.98 |
| 8 sheets, all confirmed (N1 of b2b) | 201 | **422**, names "S2" | 1.32 | 1.31 |
| OLE signature + zip | **422** (password/legacy) | — | 0.00 | |
| `uniqueCount="999999999999"` | **422** | — | 0.00 | |
| column `XFE1` (width) | 201 | **422** | 0.01 | |
| reversed `<dimension ref="C5:A1">` | 201 | **422** | 0.01 | |
| `t="str"` value split into 300k entity events (desync and split) | 201 | **422** | 0.01 | |

- **Desync:** the gate's differential tag-soup test (`workbook` filter) passes, as below.
- **Exports:** the 8 `features::exports::xlsx::tests` read rust_xlsxwriter 0.105 output back through calamine 0.39, and they pass. So does `odd_column_names_survive_json_xlsx_and_parquet_exports`. The live export test passed in the code worker's full gate.

### 4. Audit

- **`cargo audit --deny warnings`:** exit 0.
- **Without the ignore list** (`cargo audit -n -f Cargo.lock --json` from a directory outside the repo):
  - The 7 ignored vulnerabilities are all **zip 6.0.0**: 0367, 0368, 0369, 0429, 0545, 0547 and 0548. Nothing else is flagged.
  - The warnings are the 4 tracked unmaintained or unsound crates (chrono, chrono-tz, proc-macro-error, glib).
- **`cargo tree -e normal -i zip@6.0.0`:** "nothing to print". `-e normal,dev --target all` gives the same.
- **With `-e all`:** zip 6.0.0 hangs only off `[build-dependencies]` of `libduckdb-sys` (`bundled`). So every `build-only: libduckdb-sys` ignore really is build-only.
- **`cargo tree -e normal -i zip@9.9.0`:** reached through calamine 0.39.0, rust_xlsxwriter 0.105.0 and quark-core. It's the only runtime zip.

## Gate

`docs/loop/gate.sh quick workbook xlsx`: **GATE PASSED**, exit 0.
- fmt, clippy and architecture: 11 passed.
- 108 tests matched the filters and all passed:
  - 88 under `workbook`, including the 3 new `tests/versions.rs` tests and the differential test;
  - the `xlsx` filter: 8 export tests plus `odd_column_names_survive_json_xlsx_and_parquet_exports`;
  - the 1M-row export timing test is `#[ignore]`d, as before.

I didn't rerun the full gate (brief).
