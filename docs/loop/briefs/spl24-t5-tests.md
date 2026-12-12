# SPL-24 T5, two-phase workbook measure with 16-column batches: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R6, R7 and T5;
- ledger rows L104, L105 and L110, which are binding;
- `crates/quark-core/src/features/sources/workbook_import.rs` (`measure`, `column_expression`) and the Python reference `backend/app.py` (about lines 470–505), to pin the type rules exactly.

**Task:** write T5's red tests exactly as the plan lists them; change no production logic.
- **Types and values unchanged (green guards today):** a sheet with numeric, integer, fraction, date-text, timestamp-text, declared-date, 85/15 mixed (numeric with text), and plain text columns, plus a 200-column sheet that crosses batch boundaries at both 16 and 64. Assert each column's resulting type and a few values. Where Python and Rust already agree, match Python.
- **Route (red today):** DATE and TIMESTAMP `TRY_CAST`s run only for columns below 0.9 numeric and not declared as dates, and batches hold at most 16 columns. Check through captured SQL (the QueryLog pattern in `tests/source_null_fractions.rs`).
- **CI:** a one-row sparse sheet of 4,096 columns (values in A1 and the last column) confirms with a 200 in debug. Say how long it takes; if it's over about 60 s in debug, mark it `#[ignore]` and tell me.
- **Perf, `#[ignore]`, idle on this Mac in the perf profile:** confirming the spec 9 workbook (100,000 × 10) takes at most 1.6 s, and the 4,096-column sheet at most 2.5 s.

Confirm each red test fails for the right reason. You may build the perf profile once (about 4 min); keep at least 8 GiB free and delete `target/perf` afterwards.

**Gate list:** the cargo commands (`--test <binary>` for whole binaries; `gate.sh quick` takes test-name filters), and the perf command.

**Report** `docs/loop/reports/spl24-t5-tests.md`.
