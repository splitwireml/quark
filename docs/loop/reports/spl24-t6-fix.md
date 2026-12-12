# SPL-24 T6 review fixes

Worker: `spl24-t6-fix`. Status: **PASS** for the scoped fixes and required gates. Followed `_rules.md`, L112 and `spl24-t6-review.md`. Existing unrelated work was preserved; no commit, push, other agents or perf build.

## Changes

- **P2-1:** parity `text` now includes `chr(0) || '=1+1'`, `chr(7) || '-x'`, and `chr(65534) || '@x'`. Added `csv_buffered_formula_prefix_follows_illegal_character_stripping` with those same raw cells and explicit expected apostrophe-prefixed fields, in single- and multi-column modes.
- **P3-1:** parity `single_empty` now includes `chr(0)`.
- **P3-2:** `tests/buffered.rs` now compares lone CR, LF, quote, and NUL followed by `=` with `csv_line`. Its oracle strips illegal XML characters before `csv_text`, matching the old export-cell path; the buffered path receives the raw input.
- **P3-3:** `whole_days` is shared by `append_csv_field` and `write_timedelta`, with one day-in-microseconds constant.
- **P3-4:** searched crate callers; only tests use `csv_line`. Its function and re-export now have `#[cfg(test)]`, and its doc line identifies it as the test oracle.

Changed files: `tests/test_csv_export_parity.py`, `crates/quark-core/src/shared/encode/export/tests/buffered.rs`, `crates/quark-core/src/shared/encode/export/csv.rs`, and `crates/quark-core/src/shared/encode/export.rs`, plus this report.

## M3 mutation proof

Baseline: `cargo test -p quark-core --locked --lib csv_buffered` passed **2 tests**. Rebuilt the dev server and ran parity with `-k 'text or single_empty'`: **3 passed**, 28 deselected.

Saved the correct CSV module in the session temp directory, then temporarily replaced the first-legal-character formula check in `write_text_field` with `if text.starts_with(FORMULA_PREFIXES) {`, checking the raw prefix before stripping.

- `cargo test -p quark-core --locked --lib csv_buffered`: **RED**, exit 101, both tests failed. The explicit guard test reported `raw="\0=1+1", single=false`, actual `"=1+1"`, expected `"'=1+1"`. The oracle test reported actual `"=\r\n"`, expected `"'=\r\n"`.
- Rebuilt `quark-dev-server` with the mutant, then `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py -k text`: **RED**, exit 1, **1 failed, 1 passed**, 29 deselected. Case `text` differed at byte 186: actual `=` versus expected apostrophe.

Restored the saved correct module, removed the scratch copy/directory, and rebuilt the dev server before final verification. The final guard still finds the first legal character. M3 is absent from the final code and binary.

## Final verification

All commands used rustup first on PATH and `CARGO_INCREMENTAL=0`.

1. `cargo build -p quark-core --bin quark-dev-server --locked` — **PASS**, recompiled restored code.
2. `docs/loop/gate.sh quick csv_` — **PASS**, fmt, clippy with warnings denied, 11 architecture tests and 11 matching core CSV tests.
3. `cargo build -p quark-core --bin quark-dev-server --locked && QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py` — **PASS**, **31 passed**. One existing Starlette/httpx deprecation warning.
4. `docs/loop/gate.sh quick csv_ literal` — **PASS**, fmt, clippy, 11 architecture tests, 11 core CSV tests, 5 core literal matches and 1 matching integration test.
5. `git diff --check` — **PASS**.

Build/test terminals: baseline `t1vs`, mutant `t1vt`, final gates `t1vv`; each exited 0 (the mutation driver explicitly required unit exit 101 and parity exit 1).

No full suite, perf profile or cross-platform run was requested or performed. Disk remains at about 15 GiB free. CodeGraph was attempted first but reported no usable index; ordinary source search was used after that.
