# SPL-24 T7, delete a workbook cache with its last node: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R8 and T7;
- ledger rows L104, L105 and L114, which are binding;
- `docs/loop/reports/spl24-t7-tests.md`, including its cause and open-engine notes.

**Task:** make `delete_source` (`runtime/sources.rs`) remove a workbook node's cache file when no other source still uses the same `workbook_key`. Make the four red tests pass without weakening them.
- Reuse the existing removal path, including `remove_with_retry` and its Windows behavior, for the workbook key.
- Teach `Catalog::uses_cache`, or its equivalent, to count workbook sources by their `workbook_key`.
- Keep the existing CSV cache-delete tests green.
- Don't touch how engines attach caches; that is T10.

**Gate:** `docs/loop/gate.sh quick runtime::sources::tests`, then `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t7-code.md`.
