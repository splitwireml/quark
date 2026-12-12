# SPL-23 b5 fix round 1
- P2-1: `error_class` (`http/mod.rs`) returns the first plain-word `<Word> Error` segment, else the first segment, else `other`. Test `error_class_finds_the_duckdb_error_type_in_wrapped_details` covers wrapped SQL, formula and filter details; the log test now uses `Invalid SQL query: Conversion Error: …`.
- P2-2: `dev:tunnel` removed from `frontend/package.json`. No other docs mentioned it (only the old briefs and reports).
- P2-4: `tests/test_dev_servers.py::test_vite_server_has_no_host_key` (regex `\bhost\s*:`).
- P2-3: residual added to SEC-7 in `docs/security/threat-model.md`.
- Gate: quick filters passed, `pytest tests/test_dev_servers.py` 3 passed, `cargo test -p quark-core --locked` 533 lib tests plus integration passed.
