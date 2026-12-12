# SPL-23 batch 4, DuckDB hardening: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then SEC-5 and SEC-6 in `docs/security/threat-model.md` (with their **Patch** and **Test that fails today** notes) and ledger row L33 (`max_temp_directory_size` 32 GiB).

**Task:** write failing tests; change no production logic.
1. **SEC-5.**
   - A flat-file node can't `read_text` a sibling upload in the same folder: it gets a Permission Error.
   - A workbook node can't read other uploads either.
   - Each engine spills to its own `duckdb-tmp/<engine id>` folder, which is removed when the engine drops.
   - One test per node kind, following the existing `runtime/engine/tests.rs` and `runtime/dirs/tests.rs` patterns.
2. **SEC-6.** After lockdown:
   - `SET memory_limit = '1GB'` fails;
   - `current_setting('autoinstall_known_extensions')`, `autoload_known_extensions` and `allow_community_extensions` are all false;
   - `max_temp_directory_size` is 32 GiB.
3. **Guard tests (green now, must stay green):**
   - the extensions Quark relies on still work after the change. Check ICU (the `time_zones` tests), parquet, json and excel/xlsx reading, and find out whether each is statically linked or autoloaded, and say so;
   - the import connection's 1 GiB `memory_limit` from SPL-23 batch 2b still applies.

**Gate list:** the cargo filters.

**Report** `docs/loop/reports/spl23-b4-tests.md`: the failure output, the gate list, and the static-or-autoload finding for each extension.
