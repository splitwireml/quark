# SPL-22 T2 aliased-star fix

Worker: `spl22-t2-fix2`, 2026-12-12. Contract: `briefs/spl22-t2-fix2.md`, `_rules.md`, recheck P1-1 and ledger L91.

Status: PASS for requested local gates; ready for independent recheck.

## Changes

- `crates/quark-core/src/relation/target/projection/expressions.rs`: `plain_star` now requires an empty alias. Its existing relation, COLUMNS, expression and modifier checks remain intact. This closes the shared classification boundary used by `source` and `carry_position`.
- `crates/quark-core/tests/cell_edit_routes.rs`: three alias-spelling tests and one modifier test (EXCLUDE, REPLACE, RENAME, COLUMNS and qualified `s.*`). Each uses Engine with a recognized cache-backed View, reverse BIGINT first column `k = 2999 - i`, `grp`, and `price = i`. They compare nonempty totals/pages with the numbering path for dedupe, no sort, and tied sort, and require the generic route. A plain-star positive route control guards the fixture.

No existing test weakened or removed. Existing dirty files preserved; only the two files above and this report changed by this worker. No branch, commit, remote, dependency, workflow, ledger, worker-log, credential, Linear, frontend or Python changes.

## Test-first evidence and equivalence exception

Before the production change, the final fixture produced **RED** for `* AS rowid` and `*rowid`: both failed page parity on the deduped request. The fast route returned last rows (first returned price 2999, n 3000) instead of the numbered route's first rows (first price 0, n 1). The three-spelling command ran 3 tests: 2 failed, 1 passed (exit 101, hc terminal `t1q0`).

`* AS "RowID"` already stayed generic and matched numbering before the fix in this exact scenario. It is retained as a guard, but is not claimed as a RED reproduction. This differs from the recheck report's statement that all three spellings enter the fast route.

The recheck's AST equivalence argument already covers modifier siblings: `plain_star` requires empty `relation_name`, `columns = false`, null `expr`, and empty exclude/replace/rename lists; recursive `row_wise` rejects STAR. Per the brief's equivalence exception, no production mutation was needed to make these safe. The five new engine checks also ran before the fix and passed (1 test, exit 0, `t1q1`). These are baseline GREEN guards, not RED bug reproductions.

An initial fixture used a cache table named `reversed`, which the cache contract does not recognize, so all three alias checks passed vacuously. Corrected it to a separate valid `cache_<16 hex>.main.data` source and added the positive route control before the recorded RED run. No evidence from that initial run is used to establish the fix.

After adding only the alias predicate, all 10 `cell_edit_routes` tests passed (0.34 s, exit 0, `t1q2`).

## Gates

All commands export `PATH="$HOME/.cargo/bin:$PATH"` and `CARGO_INCREMENTAL=0` inside their hc terminal. Builds are debug and locked.

```sh
docs/loop/gate.sh quick \
  cell_edits_take_the_rowid_route \
  edited_views_keep_the_numbered_rows_on_the_rowid_route \
  an_edited_row_that_wins_its_group_is_kept_on_the_rowid_route \
  numbering_over_a_filter_sort_limit_group_or_distinct_stays_generic \
  other_windows_stay_generic \
  six_macro_formulas_take_the_rowid_route \
  list_literal_macro_formula \
  pattern_stars_stay_generic_but_select_list_stars_take_the_rowid_route \
  aliased_star modified_stars
```

**PASS:** fmt, workspace/all-target clippy, 11 architecture tests, all eight prior filters (one test each), `aliased_star` (3 tests), and `modified_stars` (1 test). Ends `== GATE PASSED`, exit 0 (`t1q5`).

```sh
cargo test -p quark-core --locked --test macro_routes --test sort_positions
```

**PASS:** macro_routes 7 passed (0.54 s), sort_positions 2 passed (0.11 s); exit 0.

```sh
cargo test -p quark-core --locked --test perf_acceptance \
  a_late_edited_row_wins_its_group_and_matches_numbering_at_2m_rows \
  -- --ignored --nocapture --test-threads 1
```

**PASS:** 1 passed, 0 failed, 25 filtered out (9.44 s); exit 0, `t1q6`.

An initial quick gate stopped on rustfmt's one-line formatting request, which was applied. A second invocation passed all eight original filters plus the new ones but then stopped because `macro_routes` was mistakenly supplied as a test-name filter (zero matching tests); the two integration targets were subsequently run explicitly as shown above. The final quick-gate invocation uses only valid test-name filters.

`git diff --check`: PASS. Removed the generated `target/tmp/dedupe-acceptance` fixture; no session scratch files were created.

## Limits

Local debug evidence only. Full gate, release builds, width timing, browser and live/backend runs were not requested or run. Independent recheck remains parent-owned.

## Final snapshot

SHA-256:

- `crates/quark-core/src/relation/target/projection/expressions.rs`: `d5188c8289c2cbda3b47647fad15c1d1b405842331ce3e62f72df342a87200a3`.
- `crates/quark-core/tests/cell_edit_routes.rs`: `3c34058d51fb6ca60c4a50afef1a177e216e9d63e50433c8a2575f090765adab`.
