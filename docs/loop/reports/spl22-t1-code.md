# SPL-22 T1 code

Worker: `spl22-t1-code`, 2026-12-12. Contract: T1 in `docs/perf/spl22-plan.md`, L85/L86, and the worker brief/rules.

**PASS:** all required local gates completed. Ready for independent review.

## Implementation

- `projection.rs` accepts exactly the six pinned, normalized `macro_definition` strings for `nullif`, `date_add`, `split_part`, `fdiv`, `fmod`, and `list_append`. Every catalog row for one of these names must be an internal macro with the pinned definition. Unknown definitions or user macros fail closed, including attached-catalog shadows with an identical body.
- The schema exception is exactly `main.list_value`, with an empty catalog. Its catalog rows still have to pass the existing internal, consistent, side-effect-free scalar check. Other qualified functions remain generic.
- The macOS core CI job has one separate debug step for the macro width case, with `QUARK_PERF_WIDTH=ratio`. Action SHA pins are preserved.
- Added the list-literal route/parity test before production changes: `list_append(["qty"], "grp")` failed its rowid assertion, exit 101. Added guards for identical-body user macros, a shadowed list constructor, and other qualified functions. Existing assertions and formulas are preserved.

## Changed files

1. `crates/quark-core/src/relation/target/projection.rs` — classifier changes; 236 lines, within the 250-line cap.
2. `.github/workflows/ci.yml` — macOS ratio step.
3. `crates/quark-core/tests/macro_routes.rs` — extended the tester's new route tests.
4. `crates/quark-core/tests/perf_acceptance/macros.rs` — updated the constructor-coverage comment only.
5. `tests/test_ci_supply_chain.py` — checks the macOS-only width step and its switch/command.
6. `docs/loop/reports/spl22-t1-code.md` — this report.

The pre-existing tester/analysis changes in the other perf files and the orchestrator's ledger/log/briefs remain in place.

## Timings

Debug, rustup Rust 1.97.1, DuckDB 1.5.4; no release build. Same 2M-row fixture and formulas before/after, 8 or 52 columns (30 VARCHAR at 52), dedupe `grp`, fresh filters, five-run medians. Count is the relation count; first page is the `/sql` request, including count, fractions and row fetch. All values below are **milliseconds**, shown as **8 → 52 columns**.

| Macro | Count before | Count after | First page before | First page after | Page 52/8 after |
|---|---:|---:|---:|---:|---:|
| `nullif` | 70.60 → 71.31 | 42.22 → 44.41 | 435.10 → 2932.99 | 80.25 → 88.51 | 1.10× |
| `date_add` | 71.02 → 70.68 | 42.24 → 44.24 | 452.75 → 3058.52 | 78.04 → 88.94 | 1.14× |
| `split_part` | 79.77 → 74.20 | 41.17 → 43.93 | 639.83 → 3410.97 | 76.88 → 88.84 | 1.16× |
| `fdiv` | 70.57 → 75.69 | 44.50 → 46.39 | 487.58 → 3631.24 | 77.81 → 89.16 | 1.15× |
| `fmod` | 73.93 → 93.69 | 42.18 → 53.53 | 449.08 → 3337.71 | 98.44 → 101.73 | 1.03× |
| `list_append` | 100.27 → 88.97 | 41.81 → 43.83 | 834.27 → 3644.44 | 79.26 → 88.97 | 1.12× |

The table's after values are from the caps run (`QUARK_PERF_WIDTH=all`). Both counts and pages pass 1.5×; counts pass 100 ms and pages pass 300 ms. The separate ratio-only run also passed: wide counts 43.08–45.57 ms, wide pages 88.31–90.52 ms. The before run failed every page ratio and page cap (exit 101, expected). It overlapped the initial quick gate's compilation/tests; after timing runs were sequential without another job started by this worker alongside them, so absolute before/after comparisons retain that workload caveat.

`list_append` timings retain the tester's `string_split("sku", '-')` input; the bracket literal is additionally covered by the route/parity test. Timing claims here cover the fixture and measured formulas.

## Validation

Every cargo command used `PATH="$HOME/.cargo/bin:$PATH"` and `CARGO_INCREMENTAL=0`.

| Check | Result |
|---|---|
| New list-literal test before production changes | RED, exit 101 at route assertion |
| Width case before production changes (`all`) | RED, exit 101; 165.21 s |
| Quick gate, report filters plus three added guards | PASS, including final fmt/Clippy/architecture and route-filter rerun |
| Width case, `QUARK_PERF_WIDTH=ratio` | PASS, 17.90 s test runtime |
| Width case, `QUARK_PERF_WIDTH=all` | PASS, 17.70 s test runtime |
| Ignored 2M macro parity case, explicitly selected | PASS, 16.35 s test runtime |
| `cargo test -p quark-core --locked` | PASS, 605 passed, 0 failed, 22 ignored across all summaries |
| `uv run pytest tests/test_ci_supply_chain.py -q` | PASS, final rerun: 56 passed in 0.32 s |
| `git diff --check` | PASS |

The harness skips widths when the switch is unset, so the caps run uses `all`, as documented by the tester. The full core run also covers the unset/skip path. Commands:

```sh
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0
docs/loop/gate.sh quick six_macro_formulas_take_the_rowid_route expanded_macro_bodies_already_take_the_rowid_route aggregate_unnesting_and_volatile_macros_stay_generic a_same_named_macro_in_an_attached_catalog list_literal_macro_formula matching_user_macro_bodies other_qualified_functions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance macro_formula_views_cost_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
QUARK_PERF_WIDTH=all cargo test -p quark-core --locked --test perf_acceptance macro_formula_views_cost_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
cargo test -p quark-core --locked --test perf_acceptance macro_formula_views_keep_the_same_rows_on_the_fast_and_the_numbering_path -- --ignored --nocapture --test-threads 1
cargo test -p quark-core --locked
uv run pytest tests/test_ci_supply_chain.py -q
```

## Review anchors

SHA-256:

```text
75d6f1c162464182671a3deced69b29e76d32f2b1dba4bc54d92d1c586869218  crates/quark-core/src/relation/target/projection.rs
321d43e8346689d2a2119d015de0e8156a9f53c6cf714f6561f563b52a5e2713  .github/workflows/ci.yml
9099d007ef9d1407e54459980046e4744af2b3d111f9db197673094813d75760  crates/quark-core/tests/macro_routes.rs
e26a4f161a6e928e4ca63c91702d71fb3be62aec6a73f05fd4c49427aaab2232  crates/quark-core/tests/perf_acceptance/macros.rs
1e3031df0c291422324e532481463a9ea0e191ae7160f49670301c4cee440dc5  tests/test_ci_supply_chain.py
```
