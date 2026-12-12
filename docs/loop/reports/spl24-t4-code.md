# SPL-24 T4 code: XLSX zip level 3

**PASS.** `crates/quark-core/src/features/exports/xlsx.rs` now calls
`workbook.set_zip_compression_level(3)` immediately before `save_to_writer`,
with the requested one-line L105 Q4 comment. No other production logic changed.
The test worker's tests and assertions are unchanged.

## Gates

With rustup first on PATH and `CARGO_INCREMENTAL=0`:

```sh
docs/loop/gate.sh quick sheets_are_deflated_at_zip_level_3 features::exports::xlsx::tests features::exports::tests
```

PASS, exit 0: formatting, workspace/all-target Clippy, 11 architecture checks,
the compression regression, all 13 XLSX tests, and all 13 shared export tests.

```sh
CARGO_INCREMENTAL=0 cargo test -p quark-core --profile perf --test perf_acceptance xlsx_export_at_zip_level_3_meets_its_cap -- --ignored --nocapture
```

PASS, exit 0: one test passed; median of three exports **3,926.5 ms**, below
the **4,200 ms** cap. The perf profile was built once (3m 51s).

## Before and after

| Measurement | Before, level 6 | After, level 3 |
| --- | ---: | ---: |
| 1M-row export median | 5,434.9 ms | 3,926.5 ms |
| 1M-row XLSX size | approximately 82.8 MB | 92,641,699 bytes (92.642 MB) |

The before timing is the red baseline recorded in `spl24-t4-tests.md`, not a
new baseline run. The before size is the rounded R5 baseline in
`docs/perf/spl24-plan.md`, confirmed for this comparison by the orchestrator;
R5 describes the stored sheet payload. Its rounding and scope make the size
comparison approximate. The after size is the complete HTTP response body,
identical in all three samples. Timing improved by 1,508.4 ms (27.8%); size
grew approximately 11.9%, consistent with L105 Q4.

To capture response sizes without another build, a temporary test-only print
was placed after elapsed-time capture in the perf helper. It was removed after
the run; the existing test-worker changes in that file remain intact.

## Disk and scope

Free-space checkpoints: 16.0 GiB before the perf build, 14.1 GiB after the
build while the test ran, and 15.9 GiB after cleanup, all above the 8 GiB
minimum. `target/perf` was deleted and its absence verified. No scratch
artifacts remain. No full suite, commit, push, Linear operation, or agent
launch was performed.
