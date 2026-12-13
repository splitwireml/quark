# SPL-24 T3 review: one quantile list per numeric column

Worker `spl24-t3-review`, 2026-12-12. Scope: uncommitted diff in `numeric.rs`, `box_plot.rs`, `perf_acceptance/main.rs`, plus the untracked `tests/quantile_list.rs` and `perf_acceptance/quantiles.rs`.

**Verdict: ship.** No P1 or P2.

## Checks

1. **Same values, same JSON.**
   - The list arrives as an Arrow List. `cell_json` converts each element with an empty type name (`list_json`). The scalar path only uses the type name for TIMETZ and for the HUGEINT/UHUGEINT decimal branch, and neither applies here. So an element renders exactly as a top-level scalar of the same Arrow type.
   - Scratch probe against the bundled DuckDB (1.10504.0) gives the same type in and out of a list:

     | Column type | Scalar `quantile_cont` | List form |
     |--|--|--|
     | TINYINT, INTEGER, BIGINT, HUGEINT, UBIGINT, UHUGEINT | DOUBLE | DOUBLE[] |
     | FLOAT | FLOAT | FLOAT[] |
     | DOUBLE | DOUBLE | DOUBLE[] |
     | DECIMAL(4,1), (10,2), (18,3), (38,4) | same DECIMAL | same DECIMAL[] |

     DECIMAL does not change type inside the list.
   - When the column is all NULL, every value is non-finite, or no rows match, the aggregate is SQL NULL. `stats[8]` is then `Value::Null`, and `stats[8][i]` returns `Value::Null` through serde_json's `Index` without a panic. The keys `p25`, `median` and `p75` are always written, so the result is `null`, as before. The `stats_quartiles_equal_three_separate_quantiles` test covers the all-NULL and one-row cases.
   - The response shape and key set are unchanged, so the `"stats"` cache and the histogram's reuse test (`a_histogram_reuses_the_profile_the_stats_panel_cached`) both pass.
2. **Box whiskers and outliers.** `summary` still exposes scalar `p25`, `median`, `p75` and `n`. List indices are 1-based in DuckDB, and `[1]`, `[2]` and `[3]` map to 0.25, 0.5 and 0.75. The fence, whisker and outlier expressions are unchanged and read the same columns. The ungrouped and grouped value guards pass.
3. **The tests aren't vacuous.** These ran in a scratch worktree, which has since been removed and pruned:
   - Reverting `numeric.rs` makes `stats_ask_for_one_quantile_list` fail, and the other four tests pass.
   - Reverting `box_plot.rs` makes `box_chart_asks_for_one_quantile_list` fail, and the other four tests pass.
   - Mutating the p25 index (`stats[8][1]` and `quartiles[2]`) makes all three value guards fail.
4. **Other.** Nothing wrong found.

## Findings

- **P3.** The fixture in `tests/quantile_list.rs` has no FLOAT/REAL or BIGINT/HUGEINT column. The probe above shows these types are identical in and out of the list, so this is low risk. Adding a `REAL` column to the fixture would pin that. This is optional.

## Gate

`docs/loop/gate.sh quick quantile relation::profile::numeric features::stats features::charts::box_plot features::charts::histogram` gave **GATE PASSED**: fmt, clippy, architecture tests, the 5 quantile tests, and the numeric, stats, box and histogram tests. No perf build ran.
