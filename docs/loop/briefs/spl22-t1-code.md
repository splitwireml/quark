# SPL-22 T1, allowlist the six macros: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 2 and T1;
- ledger rows L85 and L86, which are binding;
- `docs/loop/reports/spl22-t1-tests.md`.

**Task:** make the T1 red tests pass without weakening them, and keep the guards green.
- In `projection.rs`, allowlist `nullif`, `date_add`, `split_part`, `fdiv`, `fmod` and `list_append`, by their pinned definition as the plan describes. Also allow `main.list_value`, per L86(1). Add the red route test for the list literal first.
- A same-named macro in an attached catalog stays generic.
- Wire the width cases into the macOS core job of `ci.yml` with `QUARK_PERF_WIDTH=ratio`, per L86(2). Keep SHA pins and the YAML guard green.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the perf width case with `QUARK_PERF_WIDTH=ratio`, then without it (caps);
- the 2M parity case;
- `cargo test -p quark-core --locked`;
- `uv run pytest tests/test_ci_supply_chain.py -q`.

List the changed files. Report the timings at 8 and 52 columns for each macro, before and after.

**Report** `docs/loop/reports/spl22-t1-code.md`.
