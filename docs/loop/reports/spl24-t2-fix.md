# SPL-24 T2 review fix

Worker: `spl24-t2-fix`, 2026-12-12. Scope: brief `spl24-t2-fix.md`, binding ledger L107 and review P1-1 only.

**Result: PASS.** Filtered, unsorted, undeduped requests return the plain public SQL again. The rowid route for `ordered`, `page` and `kept`, including its explicit outer order, is unchanged.

## Changes

- `crates/quark-core/src/relation/builder.rs`: when sorts and dedupe columns are empty, `display` is `SELECT * FROM (SELECT * FROM {display_table}{where_shown})`. Other requests retain the existing display expression. Removed two blank lines to keep the file at the architecture gate's 250-line cap.
- `crates/quark-core/tests/late_rowid_fetch.rs`: added `filtered_unsorted_pages_return_plain_display_sql`. For the dataset, SQL View and formula SQL View, pages 1 and 3 assert the exact plain SQL, absence of `row_number` and `__quark_position`, and equality of all 100 page rows with the returned SQL executed using `LIMIT 100 OFFSET n`. Each target also checks that sorted and deduped requests still return numbered display SQL.

Existing uncommitted T2 changes and unrelated work were preserved. No other source files were edited.

## Mutation proof

1. Focused new test with the fix: **PASS**, 1 passed (terminal `t1tm`).
2. Saved the fixed builder in session scratch and temporarily replaced only the new display conditional with the old `display: format!("SELECT {select} FROM {display_relation}{order}")`.
3. Ran `cargo test -p quark-core --locked --test late_rowid_fetch filtered_unsorted_pages_return_plain_display_sql`: **expected FAIL**, exit 101 (terminal `t1tn`). The dataset's exact SQL assertion reported numbered SQL with `row_number() OVER ()`, `* EXCLUDE ("__quark_position")` and `ORDER BY "__quark_position" ASC`, instead of the expected plain SQL.
4. Restored the fix before running all final gates; the new test passed in both the quick gate and full `late_rowid_fetch` binary. Scratch backup removed.

## Final validation

All cargo commands ran with rustup first on PATH and `CARGO_INCREMENTAL=0`; no release builds.

```sh
docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path filtered_unsorted_pages_return_plain_display_sql
cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance filtered_deep_page_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
```

- Quick gate **PASS** (terminal `t1tq`): formatting, workspace Clippy with warnings denied, 11 architecture tests, and all four non-vacuous test filters.
- Four binaries **PASS** (terminal `t1tr`): 19 tests total: deferred fractions 10, late rowid fetch 4, sort stats 2, source null fractions 3.
- Width ratio **PASS** (terminal `t1ts`): offset 1,000,000, 8 versus 52 columns; dataset 4.24 → 6.60 ms, `/sql` 4.59 → 7.34 ms, both below 4×.
- `git diff --check`: **PASS**.

Initial attempts: the first terminal launch used Homebrew Rust 1.96 and stopped before compiling; explicitly setting PATH inside subsequent terminals selected Rust 1.97.1. The first quick gate caught the 252-line builder; the two blank-line removals resolved that without structural changes.

No full-suite or live UI run was requested or performed. Independent recheck remains the parent's next gate; this report records implementation validation only.
