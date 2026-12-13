# SPL-24 T7, delete a workbook cache with its last node: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R8 (N6) and T7;
- ledger rows L104, L105 and L114, which are binding;
- `features/sources/routes.rs` (`delete_node`, about line 194), `mount/workbook.rs`, and how `workbook_key` names the cache file.

**Task:** write T7's red tests; change no production logic.
- **Removed:** confirm a workbook into one node, delete the node, and the node's cache file is gone from the cache directory. Red today.
- **Shared:** two nodes on the same `workbook_key` (same workbook and sheets). Deleting the first keeps the file, and the second still reads its rows. Deleting the second removes it.
- **Untouched:** deleting a non-workbook node, such as a CSV or a database, removes no workbook cache file. Another workbook's cache file survives.
- If an open engine holds the file (for example, the node is mounted elsewhere at delete time), say what happens today and write the test to match the safest behavior you can see. Report it, and don't invent a design.

**Gate list:** the exact cargo commands (`--test <binary>` for whole binaries; `gate.sh quick` takes test-name filters).

**Report** `docs/loop/reports/spl24-t7-tests.md`.
