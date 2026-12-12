# SPL-22 T2, cell-edit numbering as source position: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl22-plan.md`: Case 1 (option 1A only) and T2;
- ledger rows L85 and L88, which are binding;
- `docs/loop/reports/spl22-t1-code.md`, for the harness and switch now in place.

**Task:** write failing tests; change no production logic.
1. **The plan's T2 red tests, exactly as listed:**
   - routes: an edit, two stacked edits, edit then formula, formula then edit;
   - deduped pages equal the numbering path, including an edited row that wins its group;
   - stays generic: numbering over WHERE, ORDER BY, LIMIT, GROUP BY or DISTINCT; `OVER (ORDER BY …)` and `OVER (PARTITION BY …)`; `rank() OVER ()`; `count(*) OVER ()`;
   - a perf width case and a 2M parity case;
   - the existing pytest stays green on both backends.
2. **Harness, per L88 (P2-2 and P2-3):**
   - make `widths()` interleave the narrow and wide runs and take the median of 7;
   - move the older `deduped_*` and `sorted` width cases behind `QUARK_PERF_WIDTH`;
   - update the pinned CI `run:` string test, if the filter changes.
   This is test-harness code, so it's in scope.

**Gate list:** the cargo filters and the perf commands.

**Report** `docs/loop/reports/spl22-t2-tests.md`.
