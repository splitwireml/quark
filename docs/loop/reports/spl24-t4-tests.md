# SPL-24 T4 red tests: XLSX zip level 3

No production logic changed. For the green checks below I added `workbook.set_zip_compression_level(3);` to `xlsx.rs` temporarily and reverted it with `git checkout`.

## Tests

1. **CI: `features::exports::xlsx::tests::sheets_are_deflated_at_zip_level_3`** (`src/features/exports/xlsx/tests.rs`)
   - Exports a 24,000-row, 4-column sheet. Reads `xl/worksheets/sheet1.xml` from the zip and inflates it.
   - Re-deflates that XML at levels 3 and 6 with the same `zip` 9.9.0 / flate2 build. quark-core already pins `zip =9.9.0`, the same crate that rust_xlsxwriter uses.
   - Asserts that the fixture tells the levels apart (level 3 is more than 5 % larger), and that the exported entry is within 2 % of the level-3 size.
   - **Why sizes, not flag bits:** zip 9.9.0's writer sets only the language-encoding and data-descriptor flags. It never sets deflate-option bits 1–2, so the flags read the same at every level.
   - **Why within 2 % and not exact:** the writer streams the XML in its own chunks. That moves its output a few hundred bytes from a one-shot deflate: today's export is 544,103 bytes against 543,726 for the level-6 reference, under 0.1 %. Levels 3 and 6 are 11 % apart on this fixture, so the check is deterministic and has a wide margin either way.
   - **Red, right reason:** `sheet1.xml is 544103 bytes deflated; level 3 gives 605544, level 6 543726`.
   - **Green with the patch:** passes, and all 13 tests in `features::exports::xlsx` pass.
2. **Perf, `#[ignore]`: `xlsx_level::xlsx_export_at_zip_level_3_meets_its_cap`** (new file `tests/perf_acceptance/xlsx_level.rs`, registered in `main.rs`)
   - Median of 3 runs of the 1M-row XLSX export, cap 4.2 s.
   - **Red:** median 5,434.9 ms, over the 4.2 s cap.
   - **Green with the patch:** 3,579.3 ms.
   - Perf profile, idle Mac.

`target/perf` deleted afterwards. 16 GiB free. `cargo fmt --check` and clippy (lib, tests, perf_acceptance) are clean.

## Gate list

```
docs/loop/gate.sh quick sheets_are_deflated_at_zip_level_3 features::exports::xlsx::tests features::exports::tests
```
- `features::exports::xlsx::tests` holds the 12 existing XLSX round-trip and limit tests plus the new one.
- `features::exports::tests` covers the shared export route and cleanup.

Perf:
```
CARGO_INCREMENTAL=0 cargo test -p quark-core --profile perf --test perf_acceptance xlsx_export_at_zip_level_3_meets_its_cap -- --ignored --nocapture
```
The old `xlsx_export_of_one_million_rows_meets_its_cap` (15 s cap) stays as it is.
