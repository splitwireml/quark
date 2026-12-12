# SPL-22 T1 review

Worker: `spl22-t1-review`, 2026-12-12. Scope: the uncommitted diff minus `docs/loop`, against `docs/perf/spl22-plan.md` T1, L85 and L86.

**Verdict: ship.** No P0 or P1 findings. Three P2s below; none blocks the commit.

## Gate (run by this reviewer)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick` with the code report's 7 filters | **GATE PASSED**: all 7 route tests ok, plus fmt, clippy and the architecture tests |
| `QUARK_PERF_WIDTH=ratio` width case (debug) | pass, 18.25 s wall time including the fixture. Worst ratios: page 90.70 / 78.0 ms (1.16×, cap 117.0), count 51.52 / 48.2 ms (list_append, cap 72.3) |
| 2M parity case (`--ignored`, debug) | pass, 16.5 s |
| `uv run pytest tests/test_ci_supply_chain.py` | 56 passed |

## Correctness checks (DuckDB 1.5.4, Python `duckdb` 1.5.4, ICU loaded)

- **The six macros and `list_value` in `duckdb_functions()`:** there is exactly one row per macro. Each is `internal` and `function_type='macro'` in `system.main`, and its `macro_definition` matches the pinned string byte for byte. The bodies use only `=`, CASE, `IS NOT NULL`, `+`, `-`, `*`, `/`, COALESCE, and the internal CONSISTENT scalars `floor`, `string_split`, `array_extract`, `list_concat` and `list_value`. All of them are row-wise and deterministic. `list_value` has two rows, both internal CONSISTENT scalars without side effects. ICU registers no rival `date_add`. `fdiv` and `fmod` by zero give NaN or inf, not an error, so neither route can fail where the other succeeds.
- **Adversarial inputs**, from their `json_serialize_sql` trees read against `row_wise`. All stay generic:
  - `nullif(row_number() OVER (), 0)` hits the WINDOW class, which is rejected.
  - `nullif((SELECT 1), 0)` and `list_append([a], (SELECT max(1)))` hit the SUBQUERY class, which is rejected.
  - `list_append([sum(qty)], 1)`: `sum` is an aggregate, so the scalar check fails.
  - `nullif(unnest([a]), 0)`: `unnest` is a table function, so the scalar check fails.
  - `list_append([a], random())`: `random` is VOLATILE, so the scalar check fails.
  - `main.nullif(...)`: the schema exemption covers only `list_value`.
  - `system.main.nullif(...)` and `system.main.list_value(...)`: any catalog is rejected.
  - `[x for x in [a]]` becomes `main.list_apply` plus a LAMBDA, so it is rejected.
  - `{'k': a}` becomes `main.struct_pack`, so it is rejected (conservative).
  - Named arguments such as `fdiv(x:=a, y:=b)` are ordinary children and get walked.
  - The parser lowercases `NULLIF`. A quoted `"NULLIF"` matches no catalog row, so the count check fails.
- **Macro arguments are walked.** They are the FUNCTION node's children, and `row_wise` recurses through every field. So the allowlist only vouches for the body; it never lets a user subexpression through.
- **Shadowing:** `GROUP BY function_name` with `bool_and` covers every catalog row, including attached ones. A user macro with an identical body fails on `internal`, and the tests prove it. The cache catalog is Quark-created, and the SQL guard refuses CREATE.
- **Is the definition text stable?** Cargo pins `duckdb = "=1.10504.0"` (bundled 1.5.4), so the text cannot drift without a deliberate upgrade. If an upgrade does change the `ToString` formatting, the check fails closed (generic, so correct but slow), and `six_macro_formulas_take_the_rowid_route…` turns red at once.

## Findings

**P2-1: no test proves the definition pin is needed.** Remove `AND macro_definition = CASE … END` from the HAVING clause and every test still passes. The shadow tests fail on `internal`, and no test can produce an internal macro whose body differs.
*Failure scenario:* a later refactor drops the pin. Then a DuckDB upgrade that redefines one of the six names as something non-row-wise gets the rowid route silently, and pages can differ from the numbering path.
*Fix (optional):* a unit test in `target/projection/tests.rs` that runs the HAVING query with one pinned body changed, by passing the macro table in or by asserting each pinned string equals the live `macro_definition`. The live-equality assert also turns an upgrade into a clear message instead of a "generic route" list.

**P2-2: the CI ratio rests on a single 5-run median per width, measured narrow first and wide second.** Local headroom is about 25–30 % (1.16× against 1.5×, roughly 27 ms absolute on the page). On a shared `macos-latest` runner, a noisy stretch that covers 3 of the 5 wide runs fails the step.
*Failure scenario:* a burst of background I/O during the 52-column pass gives a red CI that has nothing to do with the change.
*Fix (optional, only if it flakes):* interleave narrow and wide runs in `add_width_case`, or retry the case once. Not needed now. The step is quick (about 18 s locally, and the test binary is already built by the previous step).

**P2-3: L85 Q1 says "the CI width cases", but only the macro case is behind `QUARK_PERF_WIDTH`.** The older `deduped_*`/`sorted` width cases are still `#[ignore]` and enforce the caps. That is consistent with L86 (2) and T1's scope. The orchestrator should decide whether T2–T4 move their width cases onto `widths()` so the one CI step covers them. The pytest pins the exact `run:` string, so widening the filter later means updating that test too.

## Not findings (checked)

- The tests are not vacuous:
  - The route asserts check for `WHERE rowid IN (`.
  - Each numbered page is asserted non-empty before the equality check.
  - `other_qualified_functions_stay_generic` would catch the exemption being widened to any `main.` function.
  - The `fmod` line in the shadow test catches a blanket fail-closed.
  - `geomean`, `generate_subscripts` and `ago` are internal macros outside the six, so they show that an unlisted macro still fails.
- `spl22_baseline.rs` cases are all `#[ignore]`, and T1 only adds `mod` lines for it.
- The `widths()` skip path means the plain `cargo test -p quark-core` CI step does not run timings.
- Possible errors from evaluating only the selected rows (e.g. a `date_add` overflow on an unselected row) are the same pre-existing class as CAST. They are not new with T1.
