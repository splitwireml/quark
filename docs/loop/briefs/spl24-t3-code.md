# SPL-24 T3, one quantile list per numeric column: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R3 and T3;
- ledger rows L104, L105 and L108, which are binding;
- `docs/loop/reports/spl24-t3-tests.md`.

**Task:** in `relation/profile/numeric.rs` and `charts/box_plot.rs`, replace the three `quantile_cont` calls with one `quantile_cont(x, [0.25, 0.5, 0.75])` per column, and read the three values from the list. Make the red tests pass without weakening them. The value guards must stay green: same values, including NaN or inf exclusions, all-NULL, one row, and each numeric type. The `"stats"` cache that the histogram reuses must keep the same shape. Python parity is unchanged, so leave `backend/app.py` alone.

**Gate:**
- `docs/loop/gate.sh quick quantile`, plus the existing stats and chart test filters you touch;
- the perf command in the tests report. This build is allowed, about 4 min; keep at least 8 GiB free, and delete `target/perf` afterwards;
- `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t3-code.md`, with the before and after perf figures.
