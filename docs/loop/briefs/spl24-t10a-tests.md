# SPL-24 T10a, cache files can't be written through an engine: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- ledger row L120, which is binding;
- `docs/loop/reports/spl24-t10-tests.md`, especially "How read-only attach interacts with them, and a pre-existing breach";
- `runtime/engine/tests/workbook_attach.rs` (`workspace_cannot_write_an_attached_workbook_cache`, which is ignored today), `runtime/dirs.rs` (`lock_down_dirs`, `allowed_paths`) and every place an engine attaches a cache (`attach_cache`, `mount/*`).

**Task:** write T10a's red tests; change no production logic.
- **Un-ignore** `workspace_cannot_write_an_attached_workbook_cache`. It should be red today, listing every breach.
- **Add the flat-file variant:** a flat-file node, and a workspace, with a columnar cache attached. The same attack list: `COPY` to the cache, its `.wal` or the cache folder; `DETACH` and then a read-write re-`ATTACH` (every spelling); writes through it; planted files. Then a fresh engine on the same cache reads the original data, and the cache's bytes are unchanged.
- **Legitimate writers keep working:** the import or confirm path that builds a cache, re-import after eviction, and T7's delete. Name the tests that already cover them; add one if any is missing.
- Use canonical roots (the `/var` → `/private/var` note in the T10 report).

Confirm each red test fails for the right reason.

**Gate list:** the exact cargo commands.

**Report** `docs/loop/reports/spl24-t10a-tests.md`: which engine kinds are breachable today, and how.
