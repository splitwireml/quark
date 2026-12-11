# SPL-21 sort ties: fix round 2

Worker: `spl21-fix2`. Branch: `rust-desktop/macos-backlog`.

## SPL21-R3 — fixed

Generic SQL targets now append `"column" COLLATE "binary" ASC` for output
columns whose described type is `VARCHAR`. Other column types retain their
ordinary ascending tie-break. `relation/builder/sorts.rs::tie_breaks` constructs
these terms, and `build_with_rowid` uses the same terms for execution and display
SQL. User sort terms still come from the unchanged `sorts::terms` function, so
their direction and inherited collation keep their original precedence.

The local Python DuckDB reports `v1.5.4`. An executed SQL probe confirmed:

- Unquoted `COLLATE binary` is a parser error.
- Quoted `COLLATE "binary"` is accepted and orders NOCASE ties bytewise:
  sorting `a, A, b, B` by NOCASE then binary produces `A, a, B, b`.
- CHAR and TEXT describe as `VARCHAR`; arrays describe as `VARCHAR[]`.
  The exact VARCHAR check avoids applying a string collation to array columns.

The compiled Rust regressions also execute the generated quoted syntax, and the
core suite's `engine_matches_python_duckdb_version` test passes. The
existing rowid and dedupe routes are unchanged. L27's all-column width exception
still applies to generic SQL Views.

## Tests

Added `crates/quark-core/tests/sort_collations.rs`:

- `collated_sql_sort_agrees_across_fresh_engines_and_display_slice` reproduces
  the reviewer's grouped 500,000-row case, with 19-character A/a labels, constant
  price, page size 100 and offset 50,000. Both ordinary text and NOCASE variants
  run through five fresh engines. Each page must equal the corresponding slice
  of a complete, independently executed display-SQL result, and all five page
  orders must agree.
- `binary_tie_break_preserves_user_collation_and_non_text_types` checks a user's
  descending NOCASE text sort followed by binary tie-breaking. Its expected
  result is `B, b, A, a, NULL`, which also distinguishes the user's collation
  from binary primary sorting. Numeric and VARCHAR-array tie-break terms retain
  their original form; execution and display SQL agree exactly.

Both new tests were run before the production edit in hc terminal `t1gd`:
**RED**, exit 101, 0 passed / 2 failed. The large ordinary-text control completed;
the NOCASE page disagreed with the full display slice. The small case returned
`B, b, a, A, NULL` instead of the expected binary tie order.

Updated the existing grouped/joined test's exact display-SQL assertion to require
the binary term for `tag`. Its independent expected rows, result-cache, Find and
actual CSV-export assertions remain intact.

## Gates

All three required commands ran sequentially in hc terminal `t1gf`, exit 0.

| Check | Result |
|---|---|
| Quick gate, all eleven filters below | **PASS**; fmt, workspace/all-target clippy, 11 architecture checks, all eleven matching regression tests |
| `cargo test -p quark-core --locked` | **PASS**; 510 passed, 0 failed, 17 ignored |
| `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py` | **PASS**; 121 passed, 20 skipped, 12.23 s |
| `git diff --check` | **PASS**, exit 0 |

Both new tests pass in the quick gate and core suite. The large reproduction
therefore observes one page order across five fresh engines, with no display
slice mismatch, for each of the ordinary-text and NOCASE cases. The new test
file's core run completed in 2.26 s.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick \
  sorted_view_with_ties_returns_the_same_page_on_every_run \
  sorted_query_with_ties_pages_through_every_row_once \
  sorted_view_with_ties_pages_through_every_row_once \
  page_find_and_export_agree_on_a_sorted_view_with_ties \
  display_sql_of_a_sorted_view_is_a_stable_order \
  grouped_sql_sort_agrees_across_pages_find_and_export \
  one_to_many_sql_sort_agrees_across_pages_find_and_export \
  cached_dataset_sort_reuses_prewarmed_stats \
  cached_sql_sort_reuses_prewarmed_stats \
  collated_sql_sort_agrees_across_fresh_engines_and_display_slice \
  binary_tie_break_preserves_user_collation_and_non_text_types
cargo test -p quark-core --locked
QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py
```

The NOCASE regression directly covers fresh pages and the complete display-SQL
slice, as requested by the fix brief. It does not independently exercise a ready
result table, Find or an export file for collated text. Existing non-collated
grouped/joined regressions cover those consumers. No release width measurements,
Python-backend suite, full desktop/frontend gate or live UI checks were requested
or run in this round. No commits, remotes, Linear or credentials were touched.

## Candidate file identifiers

Only the two named production files, the two test files below and this report
were authored in this round. All other pre-existing worktree changes were kept.

| File | SHA-256 |
|---|---|
| `crates/quark-core/src/relation/builder.rs` | `fe0928080aebd4f798b5a3e11d49d332cbd3ed0107d0040727cfdb5745efdfcb` |
| `crates/quark-core/src/relation/builder/sorts.rs` | `0cd3e964b3349ce64bbe36d77958b90190145a7e3601200a8d2d5976f4247429` |
| `crates/quark-core/tests/sort_collations.rs` | `7b477588034442bb7c7f10f2c091f44db05bb6209806b932ba3e38d83feebd2a` |
| `crates/quark-core/tests/sort_sql_relations.rs` | `0700fb9f0544cdeebf74f9f0b0b673697d579a355f82f6907925dee29a0b48f6` |
