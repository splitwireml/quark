# SPL-22 T2, cell-edit numbering as source position: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 1, option 1A, and T2;
- ledger rows L85 and L88, which are binding;
- `docs/loop/reports/spl22-t2-tests.md`.

**Task:** make the T2 red tests pass without weakening them, and keep every guard generic.
- In the classifier (`projection.rs`; split it first, since there's a 250-line cap):
  - accept a plain `*` at subquery levels;
  - accept `row_number() OVER ()` (no partition, order or filter) over a row-wise, filter-free chain, rewritten to `rowid + 1`;
  - a `*` level must not add `rowid` again.
- **Correctness is the bar:** deduped pages must equal the numbering path, including an edited row that wins its group. Keep any edit whose numbering sits over WHERE, ORDER BY, LIMIT, GROUP BY or DISTINCT generic.
- There's no frontend change. Python gets no code change, and the shared pytest must stay green on both backends.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the width cases (`QUARK_PERF_WIDTH=ratio`, and `all` for the caps);
- the 2M parity case;
- `cargo test -p quark-core --locked`;
- the pytest file the plan names, on both backends;
- `uv run pytest tests/test_ci_supply_chain.py -q`.

List the changed files. Report the before and after timings at 8 and 52 columns.

**Report** `docs/loop/reports/spl22-t2-code.md`.
