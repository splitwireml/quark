# SPL-24 T10b, uploads can't be rewritten through an engine: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- ledger rows L120, L122, L123 and L124, which are binding;
- `docs/loop/reports/spl24-t10b-tests.md`, including its notes for you;
- `docs/loop/reports/spl24-t10a-code.md` and `spl24-t10a-fix.md`, for T10a's mechanism.

**Task:** make the eight red tests pass, reusing T10a's mechanism; don't build a second one.
- **Seal** every upload by the time `register_upload` returns, and at startup for older uploads.
- **Stop listing** an upload on any allowlist where an engine doesn't need to read it.
- Where an engine must read an upload (live scans, uncached join sides, workspace sources, uploaded `.duckdb` files), read it through a private hard link in the engine's spill folder, as `mount/attach.rs` does for caches. Then a planted `.wal` or file lands only in the engine's own folder. Keep the link logic in one place.

**R-1:** fix the same-key re-mount after eviction in `attach_alias`. Don't remove a working link unless a new one can replace it: link to a temporary name and rename it over, or re-import cleanly. The R-1 test defines the clean outcome.

**Legitimate operations** must keep working: upload, re-upload of the same name, delete (Windows relies on std ≥1.86 deleting read-only files), import and re-import, export.

**Out of scope:** the user's own attached `.duckdb` and `.db` files, used in place (PRE-1). Don't change them.

**Windows:** CI run 48976489069 is checking T10a's hard link to a read-only file right now. If it fails, the fix goes into the same shared function. Keep all linking inside `mount/attach.rs`.

**Gate:**
- `docs/loop/gate.sh quick` with the tests report's filters, plus T10a's (`cannot_write cannot_reopen lockdown cache_seal joins deleting_`);
- `cargo test -p quark-core --locked`. The only reds allowed are T10's two.

**Report** `docs/loop/reports/spl24-t10b-code.md`: the mechanism per engine kind, and every file touched.
