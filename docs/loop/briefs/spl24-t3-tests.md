# SPL-24 T3, one quantile list per numeric column: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R3 and T3;
- ledger rows L104, L105 and L108, which are binding.

**Task:** write T3's red tests exactly as the plan lists them; change no production logic.
- **Same values:** p25, median and p75 from the stats profile (`relation/profile/numeric.rs`) and the box chart (`charts/box_plot.rs`) equal three separate `quantile_cont` calls. Cover ordinary values, values that `isfinite` excludes (NaN, ±inf), an all-NULL column, one row, and integer, decimal and double types. These are green guards today.
- **Route:** the profile and box-chart SQL use one `quantile_cont(x, [0.25, 0.5, 0.75])` per column. Check it through captured SQL (the QueryLog pattern in `tests/source_null_fractions.rs`). This is red today.
- **Perf, `#[ignore]`, idle on this Mac in the perf profile:** stats are at most 90 ms and the box chart at most 50 ms, on the existing spec 9 cases.

Confirm each red test fails for the right reason.

**Gate list:** the cargo commands that run these tests (use `--test <binary>` for whole binaries; `gate.sh quick` takes test-name filters), and the perf commands.

**Report** `docs/loop/reports/spl24-t3-tests.md`.
