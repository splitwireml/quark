# SPL-24 T4, XLSX zip level 3: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R5 and T4;
- ledger rows L104, L105 (Q4: level 3) and L109, which are binding.

**Task:** write T4's red tests; change no production logic. `rust_xlsxwriter` 0.105.0 has `Workbook::set_zip_compression_level`.
- **Level check, CI:** an export's sheet part is deflated at level 3. One way: read the zip's local file header for `xl/worksheets/sheet1.xml`; the general-purpose flag bits 1–2 give the deflate option (normal vs fast or super-fast), though they may not tell 3 from 6. If that can't distinguish them, compare compressed sizes on a fixed, compressible fixture against level-6 and level-3 references written with the same crate in the test. Choose whichever is deterministic, and say why.
- **Round trip:** the existing XLSX export tests stay green; name them in the gate list.
- **Perf, `#[ignore]`, idle on this Mac in the perf profile:** the spec 9 XLSX export of 1M rows is at most 4.2 s. Today it's about 5.0 s.

Confirm each red test fails for the right reason. You may build the perf profile once (about 4 min). Keep at least 8 GiB free, and delete `target/perf` afterwards.

**Gate list:** the cargo commands (`--test <binary>` for whole binaries; `gate.sh quick` takes test-name filters), and the perf command.

**Report** `docs/loop/reports/spl24-t4-tests.md`.
