# SPL-18, macOS desktop polish: failing tests

Read `docs/loop/briefs/_rules.md` first, then `CLAUDE.md` (Atomic Design, and Motion and interaction character) and ledger row L79, which is binding.

The SPL-18 items, from the Linux parity pass; macOS items only:
- the upload progress line is tiny;
- row counts have no thousands separator ("2000000 rows");
- the page-number box is too narrow for five-digit pages;
- "Could not open source" text appears twice;
- Find has no match counter;
- the Chart canvas shows an empty "Choose a column" after a relaunch.

**Task:**
- Find each in `frontend/src`, and say where it lives.
- Write failing tests and minimal stubs; change no behaviour.
  - Use vitest for formatting helpers and components, in the frontend's existing test style.
  - Use the live harness (`frontend/tests/live`) only where a real browser is needed: the Find counter and the chart persisting across a reload.
- Root-cause the duplicate error text: is it two components rendering the same error, or one rendered twice? Test that it appears exactly once.
- For the chart: find where canvas state is saved, and why the chart's column choice isn't. Test that a saved choice survives a reload.
- The Find counter shows "N of M" and "No matches". Test the text and that it updates when you step through the matches.
- Sizes (the progress line, the page box) are hard to unit-test. Propose a cheap assertion, such as a computed min-width in a live test, or list them for manual QA in the report.

**Gate list:** the vitest and live commands.

**Report** `docs/loop/reports/spl18-tests.md`.
