# SPL-23 batch 2b, import memory: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger rows L47 and L48 (binding) and `docs/loop/reports/spl23-b2b-tests.md`: the seams, the tests and the gate list.

**Task:** make the red tests pass without weakening them.
- **Width.** Check the sheet's width before allocating any per-column state: reject over 16,384 columns. Parse column letters with checked arithmetic, so there's no panic or wrap.
- **Cell text.** Count cell-text bytes as `stage_sheet` builds values, and stop with `WorkbookTooLarge` once a sheet passes the budget. Count before cloning wherever you can.
- **DuckDB.** Set `memory_limit` to 2 GiB on the import connection. If the engine has a temp directory, confirm spilling goes to it.
- **Measure** peak RSS with `/usr/bin/time -l` on the reviewers' repros, through `quark-dev-server` (debug):
  - N1: 2.6 KB, 32 columns, 2 data rows;
  - P1-c: `r=ZZZZ1`;
  - the wide sparse row: `A1` plus `XFD1`.
  Each must be rejected, or peak under 2 GiB. Make the repro files in your scratchpad, following the reports.
- Add SEC-18 to `docs/security/threat-model.md`, in the style of the other findings, marked fixed in batch 2b.

**Gate:**
- `docs/loop/gate.sh quick` with the test report's filters;
- `cargo test -p quark-core --locked` (full).

**Report** `docs/loop/reports/spl23-b2b-code.md`: the changes, the RSS table and the gate tails.
