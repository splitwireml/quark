# SPL-23 batch 4, DuckDB hardening: review

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This review is **read-only** except your report and scratch files outside the repo.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context:
- SEC-5 and SEC-6 in `docs/security/threat-model.md`;
- ledger rows L33 and L59;
- the reports `docs/loop/reports/spl23-b4-tests.md` and `spl23-b4-code.md`.

**Probe** against debug `quark-dev-server`:
1. **SEC-5.** From a flat-file node, a workbook node, a DuckDB node and a workspace, try to read:
   - sibling uploads, using `read_text`, `read_blob`, `glob`, `read_csv` and `read_parquet` with globs;
   - other engines' spill files;
   - the cache.
   Each must be refused. Normal queries, joins, exports and imports must still work.
2. **SEC-6.** Every connection opener has the extension flags off. After lockdown:
   - no `SET` works, including through `PRAGMA` and `RESET`;
   - `INSTALL` and `LOAD` are refused, including from a URL;
   - the spill cap holds.
   Look for any code path that runs `SET` after lockdown: time zones, cancellation, query options, profiling.
3. **Spill lifecycle.** The per-engine folder is removed on drop, also when a query panics or is cancelled, and when a node is reopened. Say what happens to the folders after a crash.
4. **Regressions:**
   - performance: the cost of opening a node;
   - the UI flows: run `docs/loop/gate.sh full`, which includes the live job.

**Report** `docs/loop/reports/spl23-b4-review.md`: ranked findings, and a verdict: `ship` or `fix`.
