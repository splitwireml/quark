# SPL-20, the XLSX export row limit: failing tests

Read `docs/loop/briefs/_rules.md` first, then the SPL-20 description below and ledger row L77, which is binding.

> **Parity.** Rust answers 422 when a sheet would pass 1,048,575 data rows (`crates/quark-core/src/features/exports/xlsx.rs`, around line 94). Python's openpyxl write-only mode writes past the limit, and returns 200 with a workbook Excel must repair.
> **Late error.** Rust only finds out after streaming about 1M rows. Count each sheet's rows first (`SELECT count(*) FROM (<sql>)`) in both backends.
> **Untested boundary.** No test shows that exactly 1,048,575 rows succeed.

**Task:** write failing tests and minimal stubs; change no logic.
1. **Rust unit tests** on a pure helper, for example `fn sheet_fits(rows: u64) -> bool` near `xlsx.rs`. Stub it.
   - 1,048,575 fits and 1,048,576 doesn't.
   - The export path calls the count before writing. Prove that through a seam, or by checking that an over-limit export writes no bytes.
2. **The Python equivalent** in the Python backend's export module, with the same boundary tests.
3. **A shared test** in `tests/test_backend.py`, in its existing two-backend style. Export a query of `range(1048576)` (one column) as XLSX:
   - both backends answer 422 with the same message shape;
   - each answers within a few seconds, which shows the count happens first;
   - no partial file is left behind.
   Check how `tests/test_backend.py` runs both backends, and follow that.

**Gate list:** the cargo filter, and the pytest commands for both.

**Report** `docs/loop/reports/spl20-tests.md`.
