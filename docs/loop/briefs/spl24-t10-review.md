# SPL-24 T10, workbook nodes attach their cache read-only: security review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context:
- ledger rows L105 (the T10 drop clause), L120, L122, L123 and L126 to L130;
- the reports `spl24-t10-tests.md`, `spl24-t10a-review.md`, `spl24-t10b-review.md` and `spl24-t10-code.md`.

Threat model: one arbitrary DuckDB statement gets past the guard, inside a workbook node.

**Check:**
1. **The seal holds.** A workbook node now keeps its cache link attached for its whole life. Probe:
   - DETACH, then a read-write re-ATTACH of the link, under every spelling;
   - COPY over the link or its `.wal`;
   - CHECKPOINT;
   - writes into the attached catalog;
   - reading other caches, uploads or the workbook `.xlsx`.
   
   Is SEC-5's allowlist for this node still minimal? Are SEC-6's settings still locked? Any change to bytes another engine reads is a P1.
2. **Lifecycle:**
   - eviction or delete of the cache while a node holds its link;
   - two nodes on one key;
   - re-import;
   - T7's delete;
   - a crash mid-confirm.
3. **Correctness:** the golden values test stays byte-equal, with no re-record. Also check anything the views lose against tables: type fidelity (dates, decimals, nulls), column order, `type: TABLE` in dataset listings, and stats or sort performance on views over an attached catalog. Run one quick timing comparison on a 20k-row sheet (stats and a sorted page), before against after. Use `git stash` only on a scratch worktree copy, never the main tree.
4. **Did any SEC-5 or SEC-6 test change?** If one was weakened, it's a P1, and the drop clause applies.

**Gate:** the T10 code report's gate line.

**Report** `docs/loop/reports/spl24-t10-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
