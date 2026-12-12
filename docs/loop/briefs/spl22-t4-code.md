# SPL-22 T4, deferred null fractions: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 3, option 3b, and T4;
- ledger rows L83, L85 and L95, which are binding;
- `docs/loop/reports/spl22-t4-tests.md`;
- `CLAUDE.md` (Atomic Design, and the motion section).

**Task:** make the T4 red tests pass without weakening them, and keep the inline guards green.
- **Backend** (`pages/{service,queries,model}.rs`, plus a follow-up route for dataset and `/sql`):
  - Inline exact fractions when at most 100 rows are kept or the target has at most 100,000 rows. Otherwise `null_fraction: null` for nullable columns, and 0.0 for columns with no NULLs. The total stays exact.
  - The follow-up returns exact fractions, is cached in the stats cache for later pages, and returns 422 for a bad request, as the page route does.
- **Python** is unchanged and always inline, so the frontend must handle both.
- **Frontend** (`api.ts`, `App.svelte`, NullGauge, ColumnsMenuPopover), per L95:
  - the follow-up merges into the page, and a stale one is dropped;
  - hide-by-null skips pending columns;
  - the gauge shows its pending state in place, with a reduced-motion path;
  - reuse the existing atoms; add no new components unless the gauge truly needs one.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the frontend tests;
- the width cases with `QUARK_PERF_WIDTH=ratio`;
- `cargo test -p quark-core --locked`;
- `uv run pytest tests/test_backend.py -q` on both backends.

**Report** `docs/loop/reports/spl22-t4-code.md`, with before and after timings, including the follow-up's own time.
