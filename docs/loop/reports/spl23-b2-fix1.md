# SPL-23 batch 2, fix round 1

Worker: `spl23-b2-fix1`. Scope: the findings in `spl23-b2-review.md`, under ledger L39. Nothing was committed.

## Result

All six items are fixed. Each new test is listed below with the reason it fails on the code before this round.

- **Gate:** `docs/loop/gate.sh quick workbook_check oversized_workbook header_names_over opening_an_oversized` reports `== GATE PASSED` (fmt, clippy, architecture, filtered tests).
- **Suite:** `cargo test -p quark-core --locked` passes: 480 unit tests (469 before, plus 11 new), and every integration binary, with the same 17 ignored. 0 failed.

## Changes

`runtime/cache/workbook.rs` grew past the architecture test's 250-line cap, so it is split by responsibility:

- `workbook/check.rs` holds the budget, the check and the target reader.
- `workbook/runs.rs` holds the event scanner.
- `workbook.rs` keeps staging and `open`, and re-exports `Budget`, `BUDGET` and `WorkbookTooLarge`.

### P0: budget by a positive basename list

Each entry name is normalized as calamine's `build_zip_path_cache` does it: `\` becomes `/`, then ASCII lowercase. An entry is budgeted when its last segment is one of `.rels`, `workbook.xml.rels`, `workbook.xml`, `sharedstrings.xml` or `styles.xml`, in any folder. The code notes that a calamine bump (SEC-10), or turning on its `picture` feature, means revisiting the list.

- `workbook_check_budgets_parts_relocated_by_the_package_relationships` covers the reviewer's layout: `_rels/.rels` points at `xl/worksheets/workbook.xml`, and `xl/worksheets/sharedStrings.xml` is padded to 2 MiB. It first asserts that calamine really reads that layout.
  - **I ran it on the code before the fix, and it failed** ("the workbook is over budget: ()").
- `workbook_check_names_whole_parts_by_basename_as_calamine_looks_them_up` covers case, backslash and folder variants, plus near misses such as `sharedStrings.xml.bak` and media.

### P1: event cap

**Which bytes are scanned.** `Budget` gains `run` (`BUDGET.run` = 1 MiB; tests inject 64 KiB). The same `check` call scans:

- every whole part, in the same pass that counts it. Shared strings are then capped per event too, which limits the size of one shared string.
- every entry that `workbook.xml.rels` can name as a sheet.

A sheet can be any entry, because its path is `xl_path` plus whatever the relationship's Target says. So "the worksheets" can't be found by folder.

**How sheets are found without parsing XML.** For every entry named `workbook.xml.rels` in any folder:

1. Every quoted string is taken, split on both `"` and `'`. That covers every attribute value calamine's `RawAttrIter` can return.
2. The last `/` or `\` segment of each string, lowercased, marks any entry with that basename for scanning.

The raw bytes are trusted only when they are what calamine would decode: printable ASCII, no `&`, and any `encoding` label exactly `"utf-8"` or `'utf-8'`. If any `workbook.xml.rels` fails that test, every entry is scanned (fail-closed). Real Excel relationships pass.

**What the scanner counts.** The scanner (`runs.rs`) ends each event where quick-xml 0.41 does. I read `parser/element.rs`, `parser/pi.rs`, `reader/mod.rs` (`BangType`) and `buffered_reader.rs`.

- A tag ends at the first `>` outside quotes.
- A comment (`<!-…`) ends at the first `-->` from `<!---->` on.
- CDATA (`<![…`) ends at `]]>`.
- A processing instruction (`<?…`) ends at `?>`.
- Text runs to `<`, which also bounds entity references.

A naive `<`/`>` scanner would be bypassed by a `>` inside a quoted attribute or a comment. Any `<!` that is neither a comment nor CDATA is rejected; in practice that is a DOCTYPE, which no workbook part has.

**Tests:**

- `workbook_check_rejects_a_two_mib_data_cell`: a 2 MiB inline cell is rejected with the real `BUDGET`, through both `check` and `stage_sheet`. That holds with the sheet in `xl/worksheets/` and in `xl/media/worksheets/`.
- `workbook_check_passes_a_cell_under_the_run_cap`: a normal workbook passes, and a 60 KiB cell under a 64 KiB cap stages.
- `workbook_check_bounds_markup_as_quick_xml_reads_it`: a comment, CDATA, PI and attribute values (both quote styles), each 128 KiB with a `>` every KiB, are rejected, and so is a DOCTYPE. Repeated short forms such as `<!---->`, `<![CDATA[]]>` and `<?pi?>` pass.
- `workbook_check_runs_count_across_whole_parts_too` and `workbook_check_reads_sheet_targets_only_from_plain_relationships` cover the scan of whole parts and the plain-relationships rules.
- `workbook_check_scans_every_entry_when_targets_are_unclear` adds an `&amp;` to `workbook.xml.rels`. A media entry is then scanned, and its long run is rejected.

**Header cap.** `header_names` replaces any header over 255 bytes with its column letter, before de-duplication. Test: `header_names_over_255_bytes_fall_back_to_the_column_letter`. It checks that a 255-byte header is kept, a 256-byte one becomes `B`, and a real `B` header after it becomes `B_2`. This is Rust only, the parity gap for sub-project 5 that L39 notes.

### P2-a: media and embeddings

They are neither budgeted nor inflated, unless a relationship names one as a sheet, or the fallback above applies. Test: `workbook_check_ignores_media_and_embeddings`, with 2 MiB of `xl/media/image1.png` and 2 MiB of `xl/embeddings/oleObject1.bin` against a 1 MiB part budget. Before the fix, the media alone went over that budget.

### P2-b: one open

`open` opens the file once, checks it through `&mut BufReader<File>`, calls `rewind()`, and hands the same reader to `Xlsx::new`. `check_workbook(path, …)` remains only as a `#[cfg(test)]` wrapper. There is no behaviour test, because a race between check and read can't be tested reliably.

### P2-c: 422 when a node opens

A new `state::open_failed` maps `WorkbookTooLarge` to 422 "Workbook is too large to open", and anything else to the existing 400. `open_node_engine` and `stage_workbook` both use it, replacing the inline mapping in `catalog.rs`. Test: `opening_an_oversized_workbook_node_is_422`, an xlsx node with a 2 MiB cell. Before the fix the cell wasn't checked at all, and the status would have been 400.

## Test fixtures

- `fixtures::workbook(dir, rows, padding)` builds the workbook in any folder with any sheet data. A `padding` name that is not a standard part adds a raw entry of `A`s, which the media test uses.
- `padded_workbook` is now `workbook("xl/", ROWS, …)`.
- Padding is written as 16 KiB comments, so budget tests exercise the budget and not the event cap.
- The content-type overrides were dropped, because calamine never reads them.

### Existing tests changed (adapted, not weakened)

- `workbook_check_budget_matches_the_ledger` asserts `run: MIB` as well.
- `workbook_check_accepts_exact_budgets_and_rejects_one_byte_less` computes the exact budget over the five whole parts by name, instead of "not under `xl/worksheets/`". The old filter counted `[Content_Types].xml`, so "one byte less" would no longer have been over budget. It still checks an exact fit, one byte under on each limit, and `u64::MAX`.
- `SMALL` gains `run: 64 KiB`.

## For the orchestrator

1. **Debug-build cost:** the scanner is a per-byte state machine. `oversized_workbook_upload_is_422_and_leaves_no_node` inflates 257 MiB twice and now takes about 9 s in a debug build, where it took about 2 s. A release build is far faster. I did not add a `memchr` fast path, to keep the code small. Say if the test time matters.
2. **Double inflation:** a whole part that a relationship also names as a sheet is inflated twice, once in each pass. Only a crafted file does this, and each pass is bounded.
3. **DOCTYPE:** a DOCTYPE in any scanned part answers 422 "Workbook is too large to open". That is fail-closed but the message is misleading. Real workbooks never contain one.
4. **Memory during the check:** it holds one `workbook.xml.rels` in memory (at most `BUDGET.part`) while reading its targets. It records only targets that match an entry's basename, so a padded relationships file can't make that set large. This is marked with a `ponytail:` comment.
5. I did not re-run the reviewer's live server probes. The unit tests cover the same layouts.

## Files

- `crates/quark-core/src/runtime/cache/workbook.rs`
- `crates/quark-core/src/runtime/cache/workbook/check.rs` (new)
- `crates/quark-core/src/runtime/cache/workbook/runs.rs` (new)
- `crates/quark-core/src/runtime/cache/workbook/fixtures.rs`
- `crates/quark-core/src/runtime/cache/workbook/tests.rs` (only the moved test's trailing whitespace)
- `crates/quark-core/src/runtime/cache/workbook/tests/budget.rs`
- `crates/quark-core/src/runtime/state.rs`
- `crates/quark-core/src/runtime/sources.rs`
- `crates/quark-core/src/runtime/sources/tests.rs`
- `crates/quark-core/src/runtime/catalog.rs`
