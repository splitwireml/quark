# SPL-22, dedupe width cost: analysis and plan

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L83, which is binding.

**The issue (SPL-22):** SPL-13 made deduped pages width-independent for canonical Views and for row-wise formula and replacement Views. On 2M rows, the 52-column page runs at 1.1 to 1.2× the 8-column one. Three cases still take the slow generic path; their results are exact, but the cost grows with width:
1. **Views with a cell edit.** `buildCellEditSql` targets the row through `row_number() OVER ()`, which isn't row-wise. Measured at 3.6 s for 52 columns.
2. **Formulas that use DuckDB macro functions** (`nullif`, `date_add`, `split_part`, `fdiv`, `fmod`, `list_append`). The classifier can't prove them row-wise.
3. **Payload columns with NULLs.** Exact null fractions for a deduped page still read every nullable column of the kept rows. A unique key with about 5% NULLs per column runs 2.3× at 52 columns (271 ms, near the 300 ms cap). The perf fixture has no NULLs, so CI can't see this.

The CTO's rule: **dedupe cost must not grow with View width.**

**Open questions:**
- Cell edits: should they address rows by source position, which makes them row-wise?
- Null fractions: may they arrive after the first page?

L83 gives the defaults.

**Task:** read-only on product code. Write `docs/perf/spl22-plan.md`.
1. **Baselines.** Find the existing dedupe perf fixture and benchmark (search the docs/perf folder and tests for the SPL-13 width benchmarks). Measure all three cases at 8 and at 52 columns on 2M rows, in a debug build if a release build won't fit the disk (L37), and say which you used. Add a NULL fixture for case 3.
2. **Root causes.** For each case, find the exact code path: the classifier, `buildCellEditSql`, and the null-fraction query. Find the frontend and backend split.
3. **Options per case,** with their cost and correctness risk. For case 1:
   - **Is there a stable source position?** For example, a numbered table, `rowid`, or the source's own order. It must keep edits exact across versions, sorts and filters, and it must still work after a later step reorders the rows.
   - **Python parity:** what does the Python backend do for cell edits?
   For case 2: can the macros be allowlisted as row-wise? Check each one in DuckDB's source or docs: are they scalar and deterministic?
   For case 3: an exact cost that doesn't depend on width (sampling isn't allowed), or the follow-up request from L83(b).
4. **Recommendation:**
   - **Tasks:** an ordered list, each with red tests to write. Include width-ratio perf tests that CI can run on the existing perf harness, with a NULL fixture.
   - **Rulings:** any that the default in L83 can't cover, written as questions for the orchestrator.

Keep the plan to about 2 pages, with numbers.

**Report:** the plan path, and a summary with `hc send`.
