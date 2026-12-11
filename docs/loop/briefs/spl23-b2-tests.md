# SPL-23 batch 2, XLSX inflation budget: failing tests

Read `docs/loop/briefs/_rules.md` first, then SEC-3 in `docs/security/threat-model.md` and ledger row L33 (the budgets). Change no production code beyond a minimal stub.

**Task:** write failing tests.
1. **Workbook check tests** in `crates/quark-core/src/runtime/cache/workbook/tests.rs`, or that module's test file:
   - Build a workbook with `zip::ZipWriter`. The `zip` crate comes in through calamine; add it as a dev-dependency at the locked version if it isn't reachable yet.
   - Its shared-strings part inflates past a small **test** budget. Make the budget injectable, for example with a `check_workbook(path, budget)` stub or a budget parameter, so the test needs no gigabytes.
   - Assert the check fails with a clear error.
   - Also: a normal workbook passes, and a huge `xl/worksheets/sheet1.xml` doesn't count against the budget, because worksheets stream (L33).
2. **A route test:** uploading the over-budget workbook answers 422, or the existing invalid-upload status if the code uses one for bad files; say which. It must not answer 201, and no node may be created. Today it answers 201.

To stay fast, test the budget logic with a small injected budget, not real gigabytes.

**Gate list:** the cargo test filters.

**Report** `docs/loop/reports/spl23-b2-tests.md`: the failure output, the stub signature and the gate list.
