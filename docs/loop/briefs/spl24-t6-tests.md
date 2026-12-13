# SPL-24 T6, CSV encoder rewrite: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R4 and T6;
- ledger rows L104, L105 and L111, which are binding;
- the CSV export path: `features/exports/csv.rs`, `shared/encode/export/csv.rs`, `shared/literal.rs`, `exports/service.rs`, and Python's CSV export in `backend/app.py`.

**Task:** write T6's tests; change no production logic.
- **Byte identity, CI (a green guard today; it must stay green through the rewrite):** export one fixture through the Rust path and through Python's `csv` module, the way `backend/app.py` writes it, and compare the bytes exactly. Cover every `ExportCell` kind: NULL, quotes, commas, CR, LF and CRLF inside cells, Unicode (including astral characters), ±0.0, 1e16, 1e-5, NaN, ±inf, the largest i64 and u64, HUGEINT, DECIMAL, dates, timestamps (with and without time zones), times, intervals, blobs, lists and structs. Find the repo's existing Python-parity pattern (search `tests/` and `backend/` for differential tests) and follow it. If a kind already differs between Rust and Python today, don't hide it: record it in the report and pin today's Rust bytes for it.
- **Perf, `#[ignore]`, idle on this Mac in the perf profile:** the spec 9 CSV export of 2M rows takes at most 1.6 s. Today it's about 2.4 s.

You may build the perf profile once (about 4 min). Keep at least 8 GiB free, and delete `target/perf` afterwards.

**Gate list:** the exact commands, including the Python side (`uv run pytest …`) if the identity test lives there.

**Report** `docs/loop/reports/spl24-t6-tests.md`.
