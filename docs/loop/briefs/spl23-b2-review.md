# SPL-23 batch 2, XLSX inflation budget: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report.

**Scope:** the uncommitted diff, apart from `docs/`. Context: SEC-3 in `docs/security/threat-model.md`, ledger rows L33 and L37, and the reports `docs/loop/reports/spl23-b2-tests.md` and `spl23-b2-code.md`.

Look for:
1. **Bypasses.**
   - Any calamine or workbook open that skips the check: uploads, attach, cache rebuilds, refresh, export reading back, the Python-parity routes.
   - ZIP tricks: duplicate entry names, an entry named both `xl/worksheets/…` and something else, path case (`XL/Worksheets`), `..` names, a data descriptor lying about sizes, nested or stored entries, a ZIP64 or multi-disk archive, and a central directory that doesn't match the local headers.
   - Does calamine read anything the check exempts or skips?
2. **Is the worksheet exemption sound?** Does calamine really stream worksheets, or does it load a sheet whole when you import it? If it loads them whole, the exemption is an open bypass: quantify it.
3. **Correctness.** Error mapping, cleanup on 422, the exact-fit boundary, and a check on a time-of-check/time-of-use race between the check and the open.
4. **Cost** on a normal workbook, and on a large real one if you can make one cheaply.

**Gate:**
- `docs/loop/gate.sh quick workbook_check oversized_workbook`;
- `cargo test -p quark-core --locked`.

Disk space is tight (L37): don't create release builds.

**Report** `docs/loop/reports/spl23-b2-review.md`: ranked findings, and a verdict: `ship` or `fix`.

**Addendum (L38).** The previous reviewer was blocked before reporting. It left two leads. Verify each one; don't assume either:
- (a) `xl/_rels/workbook.xml.rels` can point sharedStrings, or styles, at a path under `xl/worksheets/`, and the check exempts that path.
- (b) calamine's worksheet reader buffers XML events and cell values, so one huge cell or row may still allocate without limit even though the reader streams.

If a lead holds, quantify it with a bounded probe, and keep peak memory under 2 GiB.
