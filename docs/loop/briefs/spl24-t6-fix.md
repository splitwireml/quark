# SPL-24 T6: review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L112 (binding) and `docs/loop/reports/spl24-t6-review.md`.

**Task:** make the fixes L112 lists, and nothing else.
1. **P2-1:** add rows to the parity `text` case in `tests/test_csv_export_parity.py`: `chr(0) || '=1+1'`, `chr(7) || '-x'` and `chr(65534) || '@x'`. Add a crate unit test with the same cells. Prove both catch the review's mutant M3 (checking the formula prefix before stripping): apply it in a scratch edit, see both go red, then revert.
2. **P3-1:** add `chr(0)` to the parity `single_empty` case.
3. **P3-2:** add text-only cells to `tests/buffered.rs`, compared with `csv_line`: a lone CR, a lone LF, a lone `"`, and an illegal character followed by `=`.
4. **P3-3:** share a single whole-days helper between `append_csv_field` and `write_timedelta`.
5. **P3-4:** put `csv_line` under `#[cfg(test)]` if no non-test code uses it; otherwise give it a doc line saying it is the test oracle.

**Gate:** commands 1 and 2 in `docs/loop/reports/spl24-t6-tests.md` (rebuild the dev server first), then `docs/loop/gate.sh quick csv_ literal`.

**Report** `docs/loop/reports/spl24-t6-fix.md`, including the mutation result.
