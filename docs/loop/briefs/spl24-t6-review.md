# SPL-24 T6, CSV encoder rewrite: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including the untracked tests. Context: `docs/perf/spl24-plan.md` (R4, T6), ledger rows L104, L105 and L111, and the reports `docs/loop/reports/spl24-t6-tests.md` and `spl24-t6-code.md`.

**Check:**
1. **Byte identity beyond the 31 cases.** Run a scratch differential of the old and new encoders over random and adversarial cells: floats near the repr switch points (1e16, 1e-4 and 1e-5, subnormals, -0.0, the largest finite values), long strings, embedded NUL, lone CR, quotes at the edges, mixed-width Unicode, and empty strings against NULL. Any byte difference is a P1.
2. **Shared callers.** `shared/literal.rs` and `shared/encode/export` may serve SQL literals, JSON, XLSX or Find. Is every other caller's output unchanged? Name them.
3. **Errors and resources.** A failed write, a cancelled stream, or a DuckDB error mid-stream still surfaces as before, and still cleans up the file. A reused buffer can't leak one row's bytes into the next.
4. **CI coverage.** Does CI actually run `tests/test_csv_export_parity.py` against the Rust backend (`QUARK_TEST_BACKEND: rust` in `ci.yml`), after building the current dev server? If not, say what to add.
5. **Tests aren't vacuous:** mutate one quoting or float rule in a scratch worktree and check that the parity test or a unit test goes red. Then remove the worktree.

**Gate:** commands 1 and 2 in the tests report. No perf build.

**Report** `docs/loop/reports/spl24-t6-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
