# SPL-24 T10a, cache files can't be written through an engine: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- ledger row L120, which is binding;
- `docs/loop/reports/spl24-t10-tests.md` (the breach section) and `docs/loop/reports/spl24-t10a-tests.md` (every engine kind, the mechanism, and the notes for you);
- `runtime/dirs.rs` (`lock_down_dirs`), `mount::database_paths`, `attach_cache`, `workbook::attach_sheet`, `AppState::open_join` / `mount_side`, and the cache publish, touch, evict and delete paths.

**Task:** make the four red seal tests pass. No engine may be able to write, replace or plant beside a cache file it attached: no `.wal` COPY, and no read-write re-ATTACH after DETACH. Every legitimate writer must keep working: import and publish, `touch` (eviction order), eviction, re-import, and T7's delete.

**Choose the mechanism by testing, and report why.** L120's candidates:
- cache files `0444` after publish, with the legitimate writers adjusted;
- `.wal` off the allowlist of read-only attachments;
- refusing DETACH.

Combine them if one isn't enough, and probe DuckDB 1.5.4's real behavior for each, for example whether a READ_ONLY attach needs `.wal` on the list.

**Platforms:** must work on macOS, Linux and Windows. If a mechanism is Unix-only, say what Windows gets instead. Don't break Windows CI: `std::fs::Permissions::set_readonly` is portable. On Windows, a read-only file can't be deleted until the flag is cleared, so T7's delete path must clear it.

**Also fix the architecture gate's two failures** from the T10 test files: the missing purpose line in `tests/workbook_node_values.rs`, and `runtime/sources/tests.rs` at 435 lines, over the 400-line cap. Split it the way earlier splits did, with no test changes.

Don't start T10 (the read-only attach for workbook nodes): this commit is the seal only. Don't change any test's assertions.

**Gate:**
- `docs/loop/gate.sh quick` with the filters in both test reports (`workbook_attach cache_seal lockdown joins deleting_a_workbook_node` plus the legitimate-writer tests);
- `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t10a-code.md`: the mechanism, why it holds after DETACH, what each platform gets, and every file touched.
