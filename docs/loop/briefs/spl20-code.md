# SPL-20, the XLSX export row limit: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L77, which is binding, and `docs/loop/reports/spl20-tests.md`.

**Task:** make the 4 red tests pass without weakening them.
- **Both backends:** before writing an XLSX sheet, run `SELECT count(*) FROM (<sql>)` and answer 422 when `!sheet_fits(rows)`, before any bytes are written. Keep the existing message wording in Rust, and use the same wording in Python.
- **Rust:** keep the streaming check as a backstop, or remove it if the count makes it dead code; say which. Check that the count respects query cancellation and the engine's lockdown (the SQL runs on the same locked engine).
- **Python:** the openpyxl write-only path checks the count first.
- Multi-sheet exports check every sheet before writing the first.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the pytest commands from the report;
- `cargo test -p quark-core --locked`.

List the changed files from `git status --short`.

**Report** `docs/loop/reports/spl20-code.md`.
