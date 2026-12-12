# SPL-22 T3 code: shared dynamic OR threshold

Worker: `spl22-t3-code`, 2026-12-12. Contract: worker brief/rules, plan Case 3 option 3a / T3, ledger L85/L92; orchestrator clarification leaves the broader after-T3 suite to CI (L93).

Status: PASS for the assigned gates. Nothing committed.

## Change

Only production edit: `crates/quark-core/src/runtime/dirs.rs`. `duckdb_config()` now sets `dynamic_or_filter_threshold` to `1000` before any connection is opened or locked down. The named `DYNAMIC_OR_FILTER_THRESHOLD` constant matches request validation's private `MAX_PAGE_SIZE`; the comment records why. Sharing that private constant would require widening the brief's production-file scope, so no request-module change was made. No tests changed or weakened by this worker.

All production connection openers use this config: node (flat file/database), workbook node, workspace, join, workbook importer, columnar importer, startup mount probe and export writer. Reader pools clone the engine primary. The columnar importer uses `duckdb_config()` before `lock_down_paths()` (`runtime/cache/columnar.rs`); the tester's lack of a direct threshold assertion on its private connection remains a coverage limit. No production test seam was added.

## Timings

Local macOS, debug, `CARGO_INCREMENTAL=0`, unchanged harness; warm-up followed by median of seven interleaved narrow/wide runs. Whole first `/sql` page over the NULL fixture, deduped on `grp` (51 kept rows), including count/stats/fetch:

| Setting | 8 columns | 52 columns | 52/8 | 1.5x gate |
|--|--:|--:|--:|--|
| Before, default 50 | 91.80 ms | 289.21 ms | 3.15x | FAIL |
| After, 1000 | 77.86 ms | 102.61 ms | 1.32x | PASS |

The wide page is about 65% faster. The before measurement was rerun by this worker using the single NULL-case filter; the after measurement came from the all-width run below. No timing-test tuning was needed. T4's deferred-fraction work remains separate.

## Validation

Every Cargo invocation used rustup first on `PATH` and `CARGO_INCREMENTAL=0`. No release build.

```sh
docs/loop/gate.sh quick dynamic_or_filter_threshold_to_1000 the_same_at_8_and_52_columns
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1
uv run pytest -q tests/test_ci_supply_chain.py -k width
cargo test -p quark-core --locked
```

- Quick gate: PASS (fmt, workspace clippy, 11 architecture tests, five threshold tests). Its seven width tests skip timings without the environment switch.
- Explicit ratio run: PASS, 7 passed / 0 failed, 132.06 s. Includes SPL-13 dedupe, SQL-route and changed-View cases, macros, cell edits, NULLs and sorted ties. All enforced ratios passed; the sorted case uses its existing relative-width gate.
- Python CI width guards: PASS, 3 passed / 55 deselected.
- Core suite: PASS, exit 0. Library: 552 passed / 1 ignored; every integration target and doc-tests passed. Performance target: 7 switch-disabled width cases passed without timing, 20 ignored cases; the explicit run above supplies width-ratio evidence.
- `git diff --check`: PASS.

Ratio mode does not enforce absolute timing caps. The ignored spec section 9 timing cases were not separately run, so this is not a new absolute-cap or release-performance proof. The broader suite belongs to the orchestrator after the T3 commit. Existing dirty files were preserved; nothing committed or pushed.

Production SHA-256: `505f336c5c801bf6d23b3fbeda58f5f6ecac516dab44e6981a7a2d10c6816698` (`crates/quark-core/src/runtime/dirs.rs`).
