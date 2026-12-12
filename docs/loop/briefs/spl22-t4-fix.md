# SPL-22 T4: review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/loop/reports/spl22-t4-review.md`, all of it;
- ledger row L97, which is binding;
- `CLAUDE.md` (the motion section).

**Task:** fix P1-1, P2-1, P2-2, P2-4 and P2-5 as L97 describes. Write each test first and watch it fail.
- **P1-1:** a frontend test for the review's failing input. Controls change, an await is pending, and the follow-up lands. The page must not take fractions for another query.
- **P2-1:** a test that a page promotion, or a cell edit, doesn't abort an in-flight follow-up.
- **P2-2:** keep the exact-fraction tests green. Report the timings for `grp` and `sku` before and after, using the interleaved median of 7.
- **P2-4:** the menu keeps one element across the pending and measured states, with a reduced-motion path.

Weaken no test.

**Gate:**
- `docs/loop/gate.sh quick`;
- `cargo test -p quark-core --locked --test deferred_fractions`, the whole file;
- the frontend tests and check;
- the width cases with `QUARK_PERF_WIDTH=ratio`;
- `uv run pytest tests/test_backend.py -q` on both backends.

**Report** `docs/loop/reports/spl22-t4-fix.md`.
