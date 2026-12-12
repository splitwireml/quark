# SPL-22 T2 review fixes

Worker: `spl22-t2-fix`, 2026-12-12. Contract: `briefs/spl22-t2-fix.md`, `_rules.md`, review P2-1/P2-2/P2-4 and ledger L90.

Status: PASS for all requested local gates; ready for the parent-owned independent recheck.

## Changes

- `crates/quark-core/src/relation/target/projection.rs`: accept a plain STAR at the direct select-list boundary in `source()`.
- `crates/quark-core/src/relation/target/projection/expressions.rs`: recursive `row_wise()` no longer accepts STAR. Nested pattern stars stay generic.
- `crates/quark-core/tests/cell_edit_routes.rs`: add a positive plain-star control and negative route checks for `* LIKE`, `* ILIKE`, and `* SIMILAR TO` (DuckDB's `~~`, `~~*`, and `regexp_full_match`).
- `crates/quark-core/tests/perf_acceptance/cell_edits.rs`: add `a_late_edited_row_wins_its_group_and_matches_numbering_at_2m_rows`. Edits row 1,999,000, well past row group 0; asserts the fast and numbered routes differ, their deduped pages/totals match, and the winning row is exactly `id` 1,998,999 with price 99,999,999.5 among 50 groups. The existing early-row tests are unchanged.
- `tests/test_ci_supply_chain.py`: extend the existing macOS width-step check to require at least six Rust function definitions matching its filter; add negative controls that simulate renaming one width case and all width cases.
- `docs/loop/reports/spl22-t2-fix.md`: this report.

No test weakened or removed. P2-3 left unchanged; its Handoff note remains parent-owned. No CI workflow, ledger, worker log, frontend, Python production, dependency, branch, commit, remote, credential or Linear changes.

## Test-first evidence

1. **P2-2 RED:** new route test failed on `* LIKE '%'` before the classifier fix: 0 passed, 1 failed. **GREEN:** same test passed after moving STAR acceptance to `source()`; all three patterns stay generic and the plain-star positive control takes the rowid route.
2. **P2-1 mutation RED:** the current import already satisfies the density assumption, so no production fix was needed. Wrote the new 2M test first, then temporarily replaced the rewrite expression with `CASE WHEN rowid >= 122880 THEN rowid + 2 ELSE rowid + 1 END`, simulating an offset after row group 0. The test failed at late-edit parity: fast route edited `id` 1,998,998 versus the numbered route's correct 1,998,999. Restored `rowid + 1`; no mutant remains. **GREEN:** 1 passed, 0 failed (8.20 s). An initial restored run exposed a test-writing mistake (`json!(GROUPS)` serializes a range); corrected the assertion to the actual group count, 50, and reran successfully.
3. **P2-4 RED:** both rename controls failed with `DID NOT RAISE AssertionError` before source coverage was added. **GREEN:** full supply-chain file, 58 passed (0.65 s).

The first hc cargo launch inherited Homebrew rustc 1.96 despite the caller PATH and failed before compiling. Every subsequent hc build exports rustup PATH and `CARGO_INCREMENTAL=0` inside the terminal command. All builds are debug and locked; no release build.

## Required gate output

All cargo commands after the initial environment failure exported `PATH="$HOME/.cargo/bin:$PATH"` and `CARGO_INCREMENTAL=0` inside their hc terminal.

```sh
docs/loop/gate.sh quick \
  cell_edits_take_the_rowid_route \
  edited_views_keep_the_numbered_rows_on_the_rowid_route \
  an_edited_row_that_wins_its_group_is_kept_on_the_rowid_route \
  numbering_over_a_filter_sort_limit_group_or_distinct_stays_generic \
  other_windows_stay_generic \
  six_macro_formulas_take_the_rowid_route \
  list_literal_macro_formula \
  pattern_stars_stay_generic_but_select_list_stars_take_the_rowid_route
```

**PASS (exit 0)**: fmt, workspace/all-targets clippy, 11 architecture tests, all eight test filters, ending `== GATE PASSED`.

```sh
cargo test -p quark-core --locked --test perf_acceptance \
  a_late_edited_row_wins_its_group_and_matches_numbering_at_2m_rows \
  -- --ignored --nocapture --test-threads 1
```

**PASS (exit 0)**: `1 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out; finished in 8.20s`.

```sh
uv run pytest tests/test_ci_supply_chain.py -q
```

**PASS (exit 0)**: `58 passed in 0.65s`.

```sh
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance \
  the_same_at_8_and_52_columns -- --nocapture --test-threads 1
```

**PASS (exit 0)**: `6 passed; 0 failed; 0 ignored; 0 measured; 20 filtered out; finished in 130.47s`.

Cell-edit count/page medians, 8 / 52 columns (ms):

| Case | Count | Page | Page ratio |
|--|--|--|--|
| One edit, grp | 45.65 / 47.17 | 80.06 / 92.23 | 1.15x |
| One edit, sku | 66.65 / 68.31 | 112.97 / 134.21 | 1.19x |
| Two edits, grp | 45.55 / 48.91 | 81.35 / 95.18 | 1.17x |
| Formula then edit, grp | 43.82 / 46.90 | 81.83 / 94.35 | 1.15x |

All six cases enforced their ratio targets, including the sorted relative-width targets. In ratio mode absolute caps are recorded only, as specified by the existing harness.

`git diff --check`: PASS.

## Limits

Local debug evidence only. No full gate, release build, live/backend, browser or frontend checks requested or run. Independent recheck and Handoff remain parent-owned.

## Final snapshot

SHA-256:

- `crates/quark-core/src/relation/target/projection.rs`: `ee29494a90ecb88f11b47b25802f2484d6228950103f4e61203490ed98add232`.
- `crates/quark-core/src/relation/target/projection/expressions.rs`: `200938e3b9815827d81c1b6c8e079560f22f679ce755141d9c98ae915163f431`.
- `crates/quark-core/tests/cell_edit_routes.rs`: `d0c8fdb97493fc65735415bff3b71a0efb3a98d2e9a7d16876507560ed54d3f2`.
- `crates/quark-core/tests/perf_acceptance/cell_edits.rs`: `3b982ca9d80569636d1a618af7ae8cdd9b08f2278ea7c2b81c8962c9e6a829f1`.
- `tests/test_ci_supply_chain.py`: `515a25943beb54dcfc332324cbf7c7fb5fcb854d64fa47861392b91b81bf7d83`.

Removed the generated `target/tmp/dedupe-acceptance` fixture after recording the gates. No session scratch files remain.
