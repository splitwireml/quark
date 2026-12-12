# SPL-24 T10b, uploads can't be rewritten through an engine: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- ledger rows L120, L122, L123 and L124, which are binding;
- `docs/loop/reports/spl24-t10a-review.md`, the section "PRE-2 (P1): uploads can be rewritten in place";
- `docs/loop/reports/spl24-t10a-code.md`, for T10a's mechanism (`files::seal`, `mount/attach.rs`);
- the attack helpers in `runtime/engine/tests/cache_seal.rs`.

**Task:** write T10b's red tests; change no production logic.
- **Breach today, red:** from a flat-file node, a workspace and a join (an uncached side), `COPY (…) TO '<upload>' (FORMAT csv, USE_TMP_FILE false)`, and any other write you find (for example a read-write ATTACH, if an upload is a `.duckdb`), must not change the upload's bytes. Then a fresh engine reads the original rows, and a re-import doesn't cache tampered data. The xlsx upload a workspace lists counts too.
- **Uploads are sealed:** an upload is read-only on disk after it arrives (upload and attach paths), and at startup for older uploads.
- **R-1 (from the T10a recheck, L124):** a workspace has sources A and B on the same key; mount A, evict the cache, then mount B. Today B fails with "could not link the cache". After T10b, B either mounts or re-imports cleanly. Write the test for the clean outcome.
- **Legitimate operations keep working:** upload, replace or re-upload of the same name, delete of a source, import and re-import from the upload, and export. Name the existing tests; add any that are missing.
- **Out of scope:** the user's own attached `.duckdb` and `.db` files (PRE-1, which needs Ali). Don't test or change those.

Use canonical roots. Confirm each red test fails for the right reason.

**Gate list:** the exact cargo commands.

**Report** `docs/loop/reports/spl24-t10b-tests.md`: which engine kinds are breachable today, and how.
