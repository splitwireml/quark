# SPL-22 T1, the macro allowlist: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. The uncommitted analysis harness (`perf_acceptance/spl22_baseline.rs`) is in scope only as far as T1 uses it. Context: `docs/perf/spl22-plan.md` (Case 2 and T1), ledger rows L85 and L86, and the reports `docs/loop/reports/spl22-t1-tests.md` and `spl22-t1-code.md`.

Check:
1. **Correctness, which matters most.** A View on the rowid route must return exactly the rows of the numbering path.
   - **The six macros and `main.list_value`:** are they really scalar, deterministic and row-wise in DuckDB 1.5.4? Read their macro definitions in DuckDB's source or in `duckdb_functions()`.
   - **Pinning by definition:** can a user-shaped input get a non-row-wise expression past the allowlist? Try nesting, a window inside a macro argument, a subquery as an argument, `list_append` of an aggregate, and a qualified or shadowed name.
   - **Is DuckDB's definition text stable** across its patch versions, given Cargo pins duckdb exactly?
2. **The CI step:** it's macOS only, `QUARK_PERF_WIDTH=ratio`, SHA-pinned and quick, and it won't flake on a slow runner. Check the margins.
3. **Tests:** they aren't vacuous, and the generic guards really are generic.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the width case with `QUARK_PERF_WIDTH=ratio`;
- the 2M parity case.

**Report** `docs/loop/reports/spl22-t1-review.md`: ranked findings, and a verdict: `ship` or `fix`.
