# SPL-23 batch 4, DuckDB hardening: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- SEC-5 and SEC-6 in `docs/security/threat-model.md`, including their **Patch** notes;
- ledger rows L33 and L59, which are binding;
- `docs/loop/reports/spl23-b4-tests.md`: the tests, the gate list and the notes.

**Task:** make the 10 red tests pass without weakening any test. Keep the guards green.
- **SEC-5:**
  - flat-file nodes get `lock_down_paths`, listing their file and its cache files;
  - workbook nodes get `lock_down_dirs(&conn, &[])` once the cache is detached;
  - each engine spills to `duckdb-tmp/<uuid>`, removed on drop, using a new function beside `configure_spill` (L59).
  - Also handle the folders a crash leaves behind: sweep `duckdb-tmp/*` at start-up, where the cache is set up. Leave it out if there's no clean seam, and say so.
- **SEC-6:**
  - `Config::with` sets the three extension flags to false on every connection opener;
  - in `lock_down`, set `max_temp_directory_size` to 32 GiB, then run `SET lock_configuration = true` last.
  - Check that no code path issues `SET` after lockdown, including `time_zones` and query cancellation.

**Gate:**
- `docs/loop/gate.sh quick` with the report's filters;
- `cargo test -p quark-core --locked` (full).

The orchestrator runs the full gate.

**Report** `docs/loop/reports/spl23-b4-code.md`.
