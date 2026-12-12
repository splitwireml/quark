# SPL-20, the XLSX export row limit: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: ledger row L77, and the reports `docs/loop/reports/spl20-tests.md` and `spl20-code.md`.

Check:
1. **Boundary:** 1,048,575 fits and 1,048,576 doesn't, in both backends. Does the limit count data rows or include the header? Check it against Excel's 1,048,576-row sheet, header included.
2. **Count first:** every XLSX sheet is counted before any bytes are written, including multi-sheet exports. Is the count the same SQL as the export, so it can't differ (`ORDER BY`, `LIMIT`, non-deterministic functions)? What does the extra count cost on a big normal export? Measure a 1M-row count against the export time.
3. **Parity:** the status and message shape are the same in both backends, and no partial file is left behind.
4. **Cancellation:** the note on non-cancellable exports is accurate, and the count doesn't add a new hang. A slow query is now run twice: say whether that matters.
5. **Tests** aren't vacuous. Would a `>` to `>=` mutation fail them?

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the pytest commands from the report.

**Report** `docs/loop/reports/spl20-review.md`: ranked findings, and a verdict: `ship` or `fix`.
