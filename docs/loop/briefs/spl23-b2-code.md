# SPL-23 batch 2, XLSX inflation budget: code

Read `docs/loop/briefs/_rules.md` first, then SEC-3 in `docs/security/threat-model.md`, ledger row L33, and `docs/loop/reports/spl23-b2-tests.md` for the stub, the tests and the gate list.

**Task:** implement `check_workbook(path, Budget)`.
- Open the workbook with the `zip` crate, as a direct dependency at the version already locked; don't add a new version.
- Stream every part except `xl/worksheets/*` through a reader that counts **actually inflated** bytes against the per-part and total budgets. Never trust the declared sizes: one test understates them.
- Call the check on every path that opens a workbook from an upload or attach before calamine, starting with `stage_workbook` and `sheet_names`. Grep for `Xlsx::new` and calamine opens. Map the failure to the upload's 4xx status, as the tests expect.
- Keep the speed cost small: it adds one decompression pass over the non-worksheet parts only.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`;
- `cargo test -p quark-core --locked`.

`gate.sh` sets `CARGO_INCREMENTAL=0` (L37). Disk space is tight: don't create release builds.

**Report** `docs/loop/reports/spl23-b2-code.md`: the call sites guarded, the timing cost on a normal workbook, and the gate tails.
