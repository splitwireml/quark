# SPL-24 T3 tests: one quantile list per numeric column

Worker `spl24-t3-tests`. No production code changed.

## Files

- `crates/quark-core/tests/quantile_list.rs` (new): value guards and route checks.
- `crates/quark-core/tests/perf_acceptance/quantiles.rs` (new): the two `#[ignore]` timing caps.
- `crates/quark-core/tests/perf_acceptance/main.rs`: `mod quantiles;` and one header-comment line.

## Tests

Fixture (`quantile_list.rs`): `main.t`, 1,000 rows in groups `g` 0..3, columns `i` INTEGER,
`d` DECIMAL(10,2), `x` DOUBLE, `edge` DOUBLE (NaN, inf, -inf, NULL mixed with ordinary values) and
`empty` (all NULL); `main.one`, one row. QueryLog on, as in `tests/source_null_fractions.rs`.
Expected values come from three separate `quantile_cont(c, p) FILTER (WHERE isfinite(c::DOUBLE))`
calls through `json_rows`, so JSON rendering (decimal, integer, double) is compared too.

| Test | What it checks | Today |
|--|--|--|
| `stats_quartiles_equal_three_separate_quantiles` | `stats` p25/median/p75 for every column of `t` and `one` equal the separate calls; all-NULL gives three nulls; one row gives its value thrice | green (guard) |
| `box_quartiles_equal_three_separate_quantiles` | ungrouped box chart, same comparison for `i`, `d`, `x`, `edge` on `t` and `one`; `empty` gives no groups | green (guard) |
| `grouped_box_quartiles_equal_three_separate_quantiles` | box chart grouped by `g`, per group | green (guard) |
| `stats_ask_for_one_quantile_list` | every logged query with `quantile_cont` has exactly one `quantile_cont(` and contains `[0.25, 0.5, 0.75]` | **red** |
| `box_chart_asks_for_one_quantile_list` | same, for the grouped box chart | **red** |
| `quantiles::stats_with_one_quantile_list_meet_their_cap` (`#[ignore]`) | spec 9 stats case (`price`, `qty > 10+run`, plus a fresh `id` filter so no run hits the response cache) at most 90 ms | **red**: 99.8 ms |
| `quantiles::box_chart_with_one_quantile_list_meets_its_cap` (`#[ignore]`) | spec 9 box chart (`price` by `region`) at most 50 ms | **red**: 61.9 ms |

Red for the right reason: the route checks fail on the logged `DESCRIBE`/query SQL showing
`quantile_cont("x", 0.25) … 0.5 … 0.75` (stats) and `quantile_cont(val, 0.25) … 0.5 … 0.75`
(box), i.e. three calls. The perf caps fail on the median only, close to the plan's 105 / 55 ms.

Note for the coder: the route check accepts any spelling with a single `quantile_cont(` and the
literal `[0.25, 0.5, 0.75]` (DuckDB logs the SQL as sent). Whether the list form keeps DECIMAL
rendering identical is for the guards to show; I couldn't check it without a duckdb CLI.

## Gate list

- `docs/loop/gate.sh quick quantile` (runs all 5 CI tests in `--test quantile_list`; the filter
  matches nothing else in the workspace's non-ignored tests).
- Direct: `cargo test -p quark-core --test quantile_list`.
- Perf (idle, this Mac; builds `target/perf` in ~4 min, delete after):
  `cargo test --profile perf -p quark-core --test perf_acceptance -- --ignored --nocapture --test-threads=1 one_quantile_list`

fmt and clippy (`--all-targets -D warnings`) clean. `target/perf` deleted after the run.
