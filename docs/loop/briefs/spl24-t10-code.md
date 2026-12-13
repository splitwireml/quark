# SPL-24 T10, workbook nodes attach their cache read-only: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- ledger rows L105 (T10 and its drop clause), L120, L122, L123 (P2-3, P3-3), L126 and L130, all binding;
- `docs/loop/reports/spl24-t10-tests.md`;
- `docs/loop/reports/spl24-t10a-code.md` and `spl24-t10b-code.md`, for the seal and the private links;
- `runtime/mount/workbook.rs`, `runtime/mount/attach.rs`, and `docs/perf/spl24-plan.md` (T10).

**Task:** a workbook node stops copying its sheets into memory. It keeps its cache attached READ_ONLY, through T10a's private link, and its views read from it.

**Tests:**
- **Un-ignore** `workbook_node_reads_its_sheets_from_the_attached_cache` and `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb`.
- **The P2-3 ruling:** `workbook_node_reads_its_sheets_from_the_attached_cache` may change its attached-path assertion. The attached path is a link inside the node's own spill folder, to the same inode as `<cache>/columnar/<key>.duckdb`, read-only. Check same device and inode on Unix, and only that it's in the spill folder elsewhere. Change nothing else in any test.

**These stay green, as they are:**
- `workbook_node_cannot_write_its_cache_or_reach_another_file`, and every `cannot_write` and `cache_seal` test;
- `lockdown::*` and the `dirs` lockdown tests;
- `workbook_node_answers_match_the_copying_node`: golden byte-equal, no re-record;
- `two_workbook_nodes_on_one_key_read_one_cache`;
- the delete-while-held test.

**The L105 drop clause:** if any SEC-5 or SEC-6 test would need weakening, stop and report instead. T10 is then dropped.

**P3-3:** the node now keeps the link attached, so the "link kept after DETACH" note is moot. Make sure no DETACH path is left over.

**Perf**, run alone on this Mac, with the disk rule:

```
cargo test -p quark-core --test workbook_node_footprint -- --ignored --nocapture five_workbook_nodes
```

The target is under 6 MB per node. Report the measured numbers.

**Gate:**
- `docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes`
- `cargo test -p quark-core --locked`

**Stage nothing and commit nothing.**

**Report** `docs/loop/reports/spl24-t10-code.md`.
