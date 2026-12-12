# SPL-24 T10, workbook nodes attach their cache read-only: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R7, R8 (N5) and T10;
- ledger rows L105 (Q3: yes, last, with a security review; dropped if SEC-5 or SEC-6 is weakened), L115 and L119, which are binding;
- `runtime/mount/workbook.rs` (about lines 60–73, which copy every sheet into memory and detach), `lock_down_dirs` and the SEC-5 and SEC-6 tests. Find what SEC-5 and SEC-6 protect: what an attached file could let a user's SQL read or write.

**Task:** write T10's red tests; change no production logic.
- **No copy:** after a default-project workbook node opens, its in-memory database holds no sheet tables; the sheets are read from the attached cache, READ_ONLY. Red today.
- **Footprint:** five confirms of the 100k × 10 workbook leave a footprint well under today's about 19 MB per node (plan R8). Record today's figure as the baseline, and keep the assertion loose enough for CI, or mark it `#[ignore]`.
- **Security, which must stay green:** with the cache attached, user SQL in the node can't write to it, can't ATTACH, COPY or read any other path, and can't reach the file outside the one allowed path. Name the existing SEC-5 and SEC-6 tests that cover this, and add any case read-only attach newly needs: for example `INSERT` or `CREATE` into the attached catalog, `DETACH`, or `ATTACH` of the same path read-write.
- **Delete while open:** T7's delete still works while this node's engine has the cache attached. Follow `deleting_a_workbook_node_whose_cache_is_open_elsewhere`.
- **Values:** pages, stats and exports from a node match today's.

**Gate list:** the exact cargo commands.

**Report** `docs/loop/reports/spl24-t10-tests.md`, including what SEC-5 and SEC-6 guard and how read-only attach interacts with them.
