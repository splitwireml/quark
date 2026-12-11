# SPL-23 batch 2: XLSX inflation budget implementation

Worker: `spl23-b2-code`. Status: **PASS** for the requested code and gates.

## Implementation

- `crates/quark-core/Cargo.toml`: moved the tester's exact `zip = 8.6.0`, deflate-only dependency from dev dependencies into production dependencies. No package or version was added to the existing lockfile; its tester-added quark-core dependency entry remains unchanged.
- `runtime/cache/workbook.rs`: replaced `check_workbook`'s stub with `ZipArchive` iteration. Every part except `xl/worksheets/*` streams to `io::sink()` through `Read::take`; `io::copy` returns the bytes actually inflated. Each part reads at most `min(part budget, remaining total) + 1` bytes before rejection. Declared ZIP sizes never decide admission. The extra byte distinguishes an exact fit from an overflow; saturating addition and remaining-budget subtraction avoid counter overflow.
- The limits remain L33's **256 MiB per non-worksheet part / 1 GiB total**. A typed `WorkbookTooLarge` error carries the required message. ZIP/read failures propagate as unreadable-workbook errors.
- `runtime/catalog.rs`: `stage_workbook` deletes a rejected upload and maps the typed budget error to **422 `{"detail":"Workbook is too large to open"}`**. Other unreadable workbooks retain 400. No pending workbook or source is registered on rejection.
- Added one unit test in `runtime/cache/workbook/tests/budget.rs`: exact per-part/total allowances pass, one byte less in either allowance fails, and `u64::MAX` allowances pass. Existing tests were preserved.

## Guarded call sites

The shared `runtime/cache/workbook.rs::open` calls `check_workbook(path, BUDGET)` immediately before the only production `Xlsx::new`.

1. `sheet_names` → `open`: covers `stage_workbook` for both `/api/nodes/upload` and `/api/projects/{project}/sources/upload`, plus sheet discovery when opening existing workbook sources.
2. `stage_sheet` → `open`: covers imports through `workbook_import::import_workbook`, including confirmation, cache recreation, workbook node opening, workspace mounting and cross-source sheet attachment.

Search: `rg -n 'Xlsx::new|open_workbook|calamine' crates --glob '*.rs'`. The other calamine opens are test-only readers of generated exports (`features/exports/xlsx/tests.rs` and `tests/odd_names.rs`). The HTTP attach service accepts only `.duckdb` / `.db`; it has no workbook parser to guard. No calamine open from an uploaded workbook bypasses the shared check.

The guard performs one additional inflation pass over non-worksheet parts per workbook open, without retaining the inflated data. Worksheet bodies are skipped. `ZipArchive`'s borrowed entry readers do not decompress skipped bodies on drop.

## Normal-workbook timing

Measured after the gates completed, using the current debug rlib and a standalone Rust probe at `/tmp/spl23-b2-timing.rs` (binary `/tmp/spl23-b2-timing`). No release build was created. Toolchain: rustup `rustc 1.97.1` / `cargo 1.97.1`.

The probe used `rust_xlsxwriter` to write one sheet with 1,001 rows × 10 unique string cells (`row-{row}-column-{col}`). The workbook is 61,300 compressed bytes: 331,636 inflated non-worksheet bytes checked and 360,567 worksheet bytes skipped, across 10 ZIP entries. Each measurement used 5 warmups followed by 101 samples; values below are warm-cache medians.

| Operation | Median |
|---|---:|
| `check_workbook(path, BUDGET)` alone | 2.204 ms |
| Direct calamine `Xlsx::new` + `sheet_names`, without guard | 30.049 ms |
| Guarded `workbook::sheet_names` | 33.294 ms |
| Observed guarded-minus-unguarded difference | 3.245 ms / 10.8% |

These are separately sampled local debug timings on one normal fixture, not a release or general workload benchmark. Raw output: `/tmp/spl23-b2-timing.log`.

## Gates and tails

Both requested commands exited **0**, using rustup first on `PATH` and `CARGO_INCREMENTAL=0`:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
docs/loop/gate.sh quick workbook_check oversized_workbook
cargo test -p quark-core --locked
```

Final quick gate: `/tmp/spl23-b2-quick-final.log`. Fmt and workspace/all-target clippy with `-D warnings` passed. Relevant tail excerpts:

```text
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test runtime::cache::workbook::tests::budget::workbook_check_accepts_exact_budgets_and_rejects_one_byte_less ... ok
test runtime::cache::workbook::tests::budget::workbook_check_counts_inflated_bytes_not_declared_sizes ... ok
test runtime::cache::workbook::tests::budget::workbook_check_ignores_worksheets_because_they_stream ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 462 filtered out; finished in 0.19s
test features::workbooks::tests::oversized_workbook_upload_is_422_and_leaves_no_node ... ok
== GATE PASSED
```

Core suite: `/tmp/spl23-b2-core.log`. **518 passed** (469 unit + 49 integration), **0 failed**, **17 existing integration tests ignored**, 0 doc tests. The unreadable-workbook and no-sheets 400 tests also passed. Tail:

```text
test result: ok. 469 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.04s
...
test date_trunc_and_strftime_use_the_session_zone ... ok
test default_zone_matches_the_machine ... ok
test icu_is_loaded ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
   Doc-tests quark_core
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`git diff --check` passed. The shared workbook file is exactly the architecture cap of 250 lines. No commit, release build, agent launch, Linear operation or credential access was performed. The full frontend/Python gate and release performance were not requested or run.
