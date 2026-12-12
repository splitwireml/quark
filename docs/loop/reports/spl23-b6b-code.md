# SPL-23 b6b code: calamine 0.39, rust_xlsxwriter 0.105, zip 9.9

## Versions

| Crate | Before | After | Pin |
|--|--|--|--|
| calamine | `=0.36.1` | `=0.39.0` | `=`. 0.40.0 exists, but it also changes XLSX parsing (padded shared-string indexes), so the preflight would have to change too. 0.39.0 clears both advisories. |
| quick-xml | `=0.41.0` | `=0.42.0` | `=`, the version calamine 0.39.0 uses. The lockfile has one quick-xml, shared with plist. |
| rust_xlsxwriter | 0.99.1 | 0.105.0 | caret, as before |
| zip | `=8.6.0` | `=9.9.0` | `=`. calamine 0.39 needs `^9.1`. Every runtime zip is now 9.9.0. |

New crates in the lockfile: cfb 0.16 (calamine's CFB reader), plus nix 0.32, constant_time_eq 0.6 and zeroize_derive (all from zip 9), and typed-path 0.13.

## calamine changelog, 0.36 to 0.39: what touches XLSX reading

- **0.37:** zip 9 and quick-xml 0.42, so the `ZipError` and quick-xml types change. Boolean cells accept only 0, 1, false and true; anything else is an error. Formula string results decode `_xHHHH_`. `x15:workbookPr` no longer resets the 1904 flag. The East Asian built-in number formats are read as dates.
- **0.38:** **the workbook part's name now comes from `_rels/.rels`.** `_xHHHH_` decoding handles every UTF-16 unit. Styles API: `read_styles` builds a full `Style` for each `<xf>` and **reads `theme/theme1.xml` first**.
- **0.39:**
  - `Range::from_sparse` returns a `Result`. We don't call it.
  - The error enums and `CellErrorType` are `#[non_exhaustive]`. Unknown `t="e"` values become `CellErrorType::Other`, read through the joined (owned-string) path. Our `cell_text` uses `to_string()`, so nothing changes for us.
  - Zip names are matched as raw bytes, and **entries are read with `enforce_header_consistency(true)`**.
  - References past the grid are errors. Reversed dimensions are ordered.
  - `uniqueCount` is reserved as `min(n, 8192)`.
  - `check_for_password_protected` now uses the `cfb` crate. Our OLE-signature reject (L44) still runs first.
  - Signatures: `Xlsx::new`, `worksheet_cells_reader` and `XlsxCellReader::next_cell` are unchanged. `DataRef` and the date types are unchanged for our use. Shared-string reading (`read_string_with_bufs`) is unchanged apart from the str API.
- **quick-xml 0.42:** the event API is now `&str` (names, attributes, text). It splits events exactly as 0.41 did: the parser, BangType and the element/comment/PI/DTD parsers are unchanged. The one addition is that each event is checked for valid UTF-8, and an invalid one is an error. The check and calamine run the same quick-xml, so both stop at that event.

## SEC-3 preflight changes

The files are now `check.rs` (budget, scan, parse), `parts.rs` (which parts are read whole) and `styles.rs` (the styles bound). See the gate section below.


The three new parse paths named in L68, each with its bound and its test. Every test was mutation-checked: I disabled each fix in turn, its own test failed, and the other two passed.

| New calamine parse path | Bound in `check.rs` | Test (`tests/versions.rs`) |
|--|--|--|
| 0.38: `_rels/.rels` `officeDocument` names the workbook part (`{xl_path}{name}`) and its rels (`{xl_path}_rels/{name}.rels`). Before, the check knew only `workbook.xml`. A renamed part got no 16 MiB limit, and its `.rels` wasn't read, so a sheet holding a 2 MiB cell went unscanned. | `workbook_parts` reads every `.rels` first, capped at 1 MiB, through quick-xml with calamine's settings. For each `Relationship` that has a value ending in `/relationships/officeDocument`, it adds the last path segment of every value, unescaped, as a workbook name. `workbook.xml` is always included. Each such name, and its `.rels`, is a whole part: the name under `WORKBOOK` (16 MiB), the `.rels` under `RELS`, and the `.rels` is kept so its sheet targets can be read. A relationship attribute that won't parse fails the check. | `workbook_check_follows_the_workbook_part_the_package_relationships_name` |
| 0.38: `theme/theme1.xml` is parsed at open (`read_theme_colors`). Before, it was unbudgeted and wasn't scanned by `sheet_names`. | Added `theme1.xml` to `WHOLE_PARTS`, so it gets the part and total budgets and the run cap. | `workbook_check_budgets_the_theme_part` |
| 0.39: `read_styles` builds one `Style` for each `<xf>`. Each one clones the font, including its `name` String, and the numFmt `format_code` String. A small `styles.xml` with one long code shared by many `<xf>` amplifies without limit. The test's ~35 KB file would take ~900 MB, and a 256 KB file could reach GBs. | A new `Styles` counter runs only on `styles.xml`. It computes `xfs × (size_of::<calamine::Style>() + 8 + longest <name> tag + longest <numFmt> tag)`, which must stay ≤ `budget.part` (256 MiB). It counts every `<xf>`, `<name>` and `<numFmt>` anywhere in the part, which over-counts and so fails closed. Real workbooks (up to Excel's 64k formats × ~1 KB) are well under. | `workbook_check_bounds_the_styles_calamine_builds` (1,000 `<xf>` rejected, 10 opens) |

Other preflight changes:
- **Zip reads match calamine 0.39:**
  - Entries are opened with `enforce_header_consistency(true)`, so a file whose local headers disagree with the central directory fails here as it does in calamine. No test was added: calamine refuses those files anyway.
  - Names come from `file_names_raw` / `name_raw`, read lossily. zip 9's `name()` returns a `Result`, and calamine no longer errors on non-UTF-8 names.
- **quick-xml 0.42 port in `cells.rs` and `strings.rs`:** names are compared as `&str`, and tag names are stored as `String`. The logic is unchanged.
- **Not changed:**
  - **Inline strings:** the reader didn't change.
  - **`uniqueCount`:** calamine now reserves at most 8192. The check's `announces_at_most` stays as defense in depth; it rejects only counts above `part / 5`.
  - **Reversed `<dimension>`:** calamine 0.39 handles these now. The check still rejects them, because the test asserts it and no real workbook writes one. I updated the comment.
  - **Grid limits:** `check_reference` stays, and now agrees with calamine's own refusal.
- **Docs:** I updated the 0.36.1 and quick-xml 0.41 references in `cells.rs` and `runs.rs`.

**Existing test assertions:** one changed, as L68 approved. `tests/versions.rs::workbook_check_parses_with_the_quick_xml_calamine_uses` now pins `=0.39.0` instead of `=0.36.1`, and its tripwire doc is kept. The test-file edits are API ports only and change no assertions:
- `tests/budget.rs` uses `part.name().unwrap()`, because zip 9's `name()` returns a `Result`.
- `tests/perf_acceptance/routes.rs` adds `.unwrap()`, because `add_worksheet_with_constant_memory` now returns a `Result`.

## Exports (rust_xlsxwriter 0.105)

`features/exports/xlsx.rs` maps `add_worksheet_with_constant_memory()`'s new `Result` through `xlsx_failed`. The export tests read their output back with calamine and pass. So does the live export test (part of `gate.sh full`, see the gate section below).

## Ignores (L67)

`.cargo/audit.toml` changes:
- **Removed:** the calamine IDs (0436, 0628) and every zip 8.6.0 ignore.
- **Still flagged:** `cargo audit` still reports 7 IDs on **zip 6.0.0**, which comes only through `libduckdb-sys`'s `[build-dependencies]`:
  - 0367, 0368, 0369, 0429, 0545, 0547 and 0548;
  - not 0546.
- **Re-added:** those 7, each with the comment `build-only: libduckdb-sys`.
- **Test change (as L67 allows):** `test_cargo_audit_no_longer_ignores_the_calamine_and_zip_advisories` now accepts an ID only on a line carrying that marker.
- **Result:** `cargo audit --deny warnings` exits 0.

## Gate

- `uv run pytest tests/test_ci_supply_chain.py -q`: 48 passed.
- `cargo audit --deny warnings`: exit 0.
- `cargo test -p quark-core --lib -- workbook xlsx`: 96 passed, including the 3 new tests.
- `docs/loop/gate.sh full`, first run: **failed in the architecture tests**.
  - `check.rs` was 393 lines, over the 250-line cap.
  - `tests/budget.rs` was 401 lines, over the 400-line cap.
  - **Fix:** `check.rs` is split by responsibility (210 lines):
    - `parts.rs` (166 lines): which entries calamine 0.39 parses whole, `entry` and `raw_basename`, the workbook name read from `_rels/.rels`, `add_targets`, and the `RELS`, `WORKBOOK` and `WHOLE_PARTS` limits.
    - `styles.rs` (34 lines): the `Styles` bound.
    - `check.rs` re-exports `add_targets` and `is_whole_part`, so the test imports don't change.
  - **Fix:** in `budget.rs`, `edited` binds the part name once (399 lines).
- **Full gate re-run after the orchestrator cleared `target/debug`** (cold build, `CARGO_INCREMENTAL=0`): **GATE PASSED, exit 0**.
  - fmt and clippy clean.
  - cargo: 601 passed, 0 failed (core and tauri).
  - pytest against Rust: 184 passed, 20 skipped.
  - pytest against Python: 200 passed, 4 skipped.
  - The frontend (tests, check, build) and the live job (Playwright webkit, including the live export test) passed.
- **L70, Windows CRLF:** `versions.rs::workbook_check_parses_with_the_quick_xml_calamine_uses` matched `"\ncalamine = …\n"`, `"\nname = \"quick-xml\"\n"`, `"\nname = \"{name}\"\n"` and `"\nversion = \""` against `Cargo.toml` and `Cargo.lock`. A CRLF checkout breaks all four.
  - **Fix:** they are now line-based: `lines()` plus `trim_end()`, through a `has_line` helper and `find_map(... strip_prefix("version = \""))`. The quick-xml pin read also trims. The assertions are the same.
  - **Verified:** I converted both files to CRLF temporarily (6,059 CRs in `Cargo.lock`). The test passed, and both files were restored with 0 CRs. `gate.sh quick workbook_check_parses_with_the_quick_xml` passed.
  - **Other tests:** a grep of the Rust test sources for `\n`-anchored matches on files read from disk found no others. `registry/tests.rs:55` reads a JSON file our own code writes, not a checked-out file. The `\r\n` matches are HTTP and CSV output. Python reads files in text mode, which normalizes CRLF.

## Timing (debug build)

The test imports a 50,000 × 10 workbook: half numbers, half strings, written by rust_xlsxwriter 0.99 and reused for both runs. Each run is `sheet_names` plus `stage_sheet`, 3 runs each:
- **Before** (calamine 0.36.1): 7.79 s, 7.87 s, 8.02 s.
- **After** (calamine 0.39.0): 8.18 s, 8.15 s, 8.25 s.

That's about 4% slower. Possible causes are the per-event UTF-8 validation and the extra pre-pass over `.rels`. The scratch timing test has been removed.

## Changed files (`git status --short`)

```
 M .cargo/audit.toml
 M Cargo.lock
 M crates/quark-core/Cargo.toml
 M crates/quark-core/src/features/exports/xlsx.rs
 M crates/quark-core/src/runtime/cache/workbook.rs
 M crates/quark-core/src/runtime/cache/workbook/cells.rs
 M crates/quark-core/src/runtime/cache/workbook/check.rs
 M crates/quark-core/src/runtime/cache/workbook/runs.rs
 M crates/quark-core/src/runtime/cache/workbook/strings.rs
 M crates/quark-core/src/runtime/cache/workbook/tests/budget.rs
 M crates/quark-core/src/runtime/cache/workbook/tests/versions.rs
 M crates/quark-core/tests/perf_acceptance/routes.rs
 M docs/loop/ledger.md
 M docs/loop/workers-log.md
 M tests/test_ci_supply_chain.py
?? crates/quark-core/src/runtime/cache/workbook/parts.rs
?? crates/quark-core/src/runtime/cache/workbook/styles.rs
?? docs/loop/briefs/spl23-b6b-code.md
?? docs/loop/briefs/spl23-b6b-tests.md
?? docs/loop/reports/spl23-b6b-code.md
?? docs/loop/reports/spl23-b6b-tests.md
```

Mine: everything above except `docs/loop/ledger.md`, `docs/loop/workers-log.md`, the two briefs and `reports/spl23-b6b-tests.md`, which were already modified or untracked when I started. `tests/test_ci_supply_chain.py` already had the b6b tests, and I changed the one ignore test L67 allows. `workbook.rs` gains only `mod parts;` and `mod styles;`.
