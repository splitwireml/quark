# SPL-24 T6: CSV encoder rewrite

Worker: `spl24-t6-code`. Binding: L104, L105, L111; plan R4/T6.

## Change

- `features/exports/csv.rs` reuses one 64 KiB-capacity String across the header and all rows. Each field appends directly; there is no per-row `Vec<Option<String>>` or newly allocated line String.
- `shared/encode/export/csv.rs` borrows Arrow UTF-8 text, removes illegal XML characters before detecting formula prefixes, and quotes/escapes into that same buffer. TIMETZ and complex values retain the existing export-cell conversion. Scalar formatting appends into the output; durations retain Python's day/comma form and its CSV quoting.
- `shared/literal.rs` writes finite floats directly with stdlib formatting. Scientific exponents retain Python's sign and minimum two digits. The existing allocating `python_float_repr` entry point delegates to the same writer, preserving SQL literal and nested JSON callers.
- `features/exports/service.rs` uses a 1 MiB BufWriter for CSV.
- No dependencies added. Existing `csv_text` and `csv_line` interfaces remain available. No changes to the tester-owned parity or perf cases.

## Validation

All Cargo commands used rustup first on PATH and `CARGO_INCREMENTAL=0`.

1. `docs/loop/gate.sh quick csv_`: PASS. Fmt, workspace/all-target Clippy with warnings denied, 11 architecture tests, and 10 matching CSV tests. This includes the added buffered-field regression and differential float check: 100,000 deterministic float bit patterns plus zero, negative zero, both notation boundaries, NaN and infinities against the previous formatter, including append-to-existing-buffer behavior. The first attempt caught two prohibited `expect()` calls; the final implementation removes them.
2. `cargo build -p quark-core --bin quark-dev-server --locked && QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py`: PASS, freshly rebuilt server; 31 passed in 2.02 s. One existing FastAPI/Starlette deprecation warning.
3. `cargo test -p quark-core --profile perf --locked --test perf_acceptance -- --ignored --nocapture csv_export_with_the_buffered_encoder_meets_its_cap`: PASS, **1421.1 ms** (median of 3), cap 1600 ms; 1 test passed. The one perf build took 3m 57s.
4. `cargo test -p quark-core --locked`: PASS (exit 0). 564 library unit tests passed, 1 ignored; every integration target and doc-tests passed, including the 4096-column confirm test.

Parity contract SHA-256 (unchanged): `7da3e7a85f5652d8d8628090f002f97e71f391939d792cdbc6d997abab5a4cee`.

## Performance and disk

- Before: **2424.9 ms**, median of 3, from `spl24-t6-tests.md` (tester observation, not remeasured by this worker).
- After: **1421.1 ms**, median of 3; cap **1600 ms**. Reduction **1003.8 ms (41.4%)**, or **1.71x** the previous throughput for this fixture.
- Exactly one perf build. Free disk: 15 GiB before; minimum observed 13 GiB during the benchmark (above the 8 GiB floor); 15 GiB after deleting `target/perf`. The directory is confirmed absent.
- No other build or test overlapped the timing run. Background desktop activity remained: at benchmark startup, FileProvider was about 64% of one core; Sunshine 11%, Herdr 9%, video encoder 7%, WindowServer 7%, and Spotlight 3%. The cap passed under that load; a strictly idle comparison to the tester baseline is not established.

## Cheap encoding profile (separate from acceptance timing)

Ran the already-built perf test executable once more; no additional build. Started `sample <pid> 2 1 -file ...` when its first `.export-*.csv` appeared. The profiled run also passed at 1432.1 ms, but that figure is excluded from the improvement calculation above.

Within the sampled writer's `write_csv` subtree, **about 66% remains in encoding and row bookkeeping**, including Arrow-to-cell conversion, string filtering/escaping and scalar formatting. This is a short diagnostic sample, not an end-to-end wall-time or all-thread CPU fraction.

| Writer subtree | Inclusive samples | Share of 789 `write_csv` samples |
| --- | ---: | ---: |
| Encoding and row bookkeeping | 523 | 66.3% |
| BufWriter flush to `write` syscall | 135 | 17.1% |
| Fetching/converting the next Arrow batch | 129 | 16.3% |
| Batch release/data-row check | 2 | 0.3% |

The 523 encoding samples are the disjoint immediate subtrees with counts `470 + 23 + 15 + 6 + 5 + 4`. The two large encoding subtrees enter `append_csv_array`/`write_text_field`; the smaller ones include inlined loop work and row-buffer copying. The Arrow subtree enters `ArrowStream::next`; the write subtree enters `BufWriter::write_all_cold -> flush_buf -> File::write -> write`. No nested inclusive counts were added twice. The raw sample SHA-256 was `a2585e9a7f8bbfe7254168c3197dd97d2389d741fdd45d566079b3bef95f003e`; temporary profiling files are removed after extracting these counts.

## Final state

All requested gate commands passed, in the required order. `git diff --check` passes. `target/perf` and the temporary profiling directory are absent; 15 GiB is free. The tester-owned parity file retains the SHA-256 above. No commit, push, dependency, Linear or frontend changes. Timing was observed with background desktop activity as recorded above; no Windows measurement.
