# SPL-23 b6b fix round 1 (worker spl23-b6b-fix1)

All four findings fixed, per L71. Each has a test that failed before its fix, and every fix survived no mutant.

## One deviation to rule on: P2-c uses 64, not 32

The brief says to add 32 bytes per `<xf>`. But calamine 0.39's longest built-in format code is 50 bytes: id 44, `_($* #,##0.00_);_($* (#,##0.00);_($* "-"??_);_(@_)`, in `builtin_format_code_by_id`. So 32 isn't an upper bound.

I used `BUILT_IN_CODE = 64`: the 50 bytes, rounded up to the allocator's size class. L71 asks only for "a constant", so this stays within it.
- **Cost:** about 1.1 M `<xf>` now fit under the 256 MiB styles bound, down from about 1.6 M. Excel caps cell formats at 64,000.
- **To get the brief's exact number:** set it back to 32 and change the test's `+ 50` to `+ 32`.

## Fixes

| Finding | Change | Test (`tests/versions.rs`, unless noted) | Before the fix |
|--|--|--|--|
| **N1** | `check.rs` `parse` keeps a `depth` counter: `Start` adds 1, `End` subtracts 1 (saturating). Past `MAX_DEPTH = 1_000`, it fails with `WorkbookTooLarge`. | `workbook_check_rejects_nesting_deeper_than_the_cap`: a depth of exactly 1,000 passes, 1,001 is refused, and a normal workbook passes. | Failed: 1,001 deep was accepted. |
| **P2-a** | No code change. | `tests/test_ci_supply_chain.py`, 3 new tests, all reading `Cargo.lock` with `tomllib`. Details below. | Every case in the parametrized test was mutation-checked. |
| **P2-b** | `parts.rs` `workbook_parts` gives all `.rels` parts 4 MiB together (`ALL_RELS`). Each one still has its own 1 MiB limit. | `workbook_check_caps_the_relationships_it_reads_first_at_four_mib`: 7 extra `.rels` of 512 KiB each, plus the real one, pass. 8 are refused, by `check_workbook` and by `sheet_names`. | Failed: 8 were accepted. |
| **P2-c** | `styles.rs` adds `BUILT_IN_CODE` (64) to each `<xf>`, plus a doc line: in footprint, `Vec<Style>` growth roughly doubles the bound. | `styles_bound_counts_a_built_in_format_code_for_each_xf`: one `<xf>` counts at least `size_of::<Style>() + 50`. | Failed: the old count was `size_of + 8`. |

The three P2-a tests:
- `test_cargo_lock_keeps_zip_6_build_only`: every `zip` is either 6.0.0 or at least 9.0.5, and no crate other than `libduckdb-sys` depends on zip 6.0.0. It handles the bare `"zip"` that Cargo writes when only one version is locked.
- `test_zip_lock_check_sees_unpatched_and_runtime_zips`: 5 cases.
- `test_zip_6_is_not_in_the_runtime_graph`: `cargo tree --locked --offline -e normal --target all -i zip@6.0.0` must print nothing.
  - It skips when cargo is missing or can't resolve offline, which is the case in the `python` CI job.
  - It does run in the `core` job's pytest, after the build there, and it ran here.

## Mutation checks

Every mutant failed its test:

| Mutant | Result |
|--|--|
| `MAX_DEPTH` set to 1,001 | Killed |
| The `End` decrement removed | Killed |
| The cap check changed to `MAX_DEPTH * 100` | Killed |
| `ALL_RELS` set to 5 MiB | Killed |
| `left -= read` removed | Killed |
| `BUILT_IN_CODE` set to 32 | Killed |
| The lock with zip 9.9.0 changed to 8.0.0 | Flagged: `zip 8.0.0 is below 9.0.5` |
| calamine given a dependency on `"zip 6.0.0"` | Flagged: `calamine needs zip 6.0.0` |
| The `cargo tree` target changed to `zip@9.9.0` | The test failed |

## Live probes

- **Server:** debug `target/debug/quark-dev-server`, rebuilt from this tree, with fresh data and cache directories for each run.
- **Measurement:** the server ran under `/usr/bin/time -l`, and a `footprint` watchdog checked it every 0.2 s, set to kill it above 2.5 GiB. The watchdog never fired.

| Probe | Upload | Confirm | Peak footprint |
|--|--|--|--|
| Small valid workbook (control) | 201 | 200 | 13.6 MB |
| **N1:** the reviewer's shape, one cell then `<a>` repeated for 2.6 GiB after `</sheetData>`. The upload is 2,713,785 bytes. | 201 | **422** in 0.011 s | **11.1 MB** (the server died at 2.5 GiB before) |
| **P2-b:** 3,000 `x{i}/_rels/.rels` of 1 MiB of whitespace each. The upload is 3,431,105 bytes. | **422** in **0.064 s** (49 s before) | — | 9.0 MB |

## Gate

- **`docs/loop/gate.sh quick workbook xlsx`:** GATE PASSED, exit 0.
  - Architecture: 11 passed.
  - `workbook`: 91 passed (88 before, plus the 3 new tests).
  - `xlsx`: 8 + 1 passed.
- **`cargo test -p quark-core --locked`:** exit 0, with 589 passed, 0 failed and 17 ignored.
- **`uv run pytest -q tests/test_ci_supply_chain.py`:** 55 passed.

## Files

- `crates/quark-core/src/runtime/cache/workbook/check.rs`: `MAX_DEPTH`, and the depth counter in `parse`.
- `crates/quark-core/src/runtime/cache/workbook/parts.rs`: `ALL_RELS`, and the running allowance in `workbook_parts`.
- `crates/quark-core/src/runtime/cache/workbook/styles.rs`: `BUILT_IN_CODE` and the doc line.
- `crates/quark-core/src/runtime/cache/workbook/tests/versions.rs`: 3 tests.
- `tests/test_ci_supply_chain.py`: 3 tests, and the `shutil`, `subprocess` and `tomllib` imports.

I deleted my scratch files (probe scripts, inputs, server directories and logs).
