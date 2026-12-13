# SPL-24 T10 recheck: review fixes (ledger L131)

Worker: spl24-t10-recheck. Read-only, apart from this report.

**Verdict: ship.** There is no P0 or P1. P3-1, P3-2, P3-3 and the P2-1 doc are fixed as L131 rules. The P3-1 mutant turns its test red. One new finding needs a ruling: the P3-1 check adds about 0.45 ms to every `datasets()` call, which every dataset page, stats and SQL-target request makes, on every engine kind (P2-A). A short fix brings that back to old cost. I recommend taking it before the commit, but it does not block.

Scope: the uncommitted diff outside `docs/loop`. I ran the mutants and probes in a scratch worktree of `632b2cb` plus this diff, which `diff -r` showed matched the main tree. Its build artefacts went under their own hashes in the shared `target/`. I deleted them and removed the worktree. I used no `git stash`.

## Each finding against L131

| Finding | L131 ruling | Status |
|--|--|--|
| P3-1 | Trust `quark:sheet:` only when the catalog it names is attached here (`duckdb_databases()`); add a test | **Fixed.** `describe.rs:37-42`: a view is a `TABLE` only if it is in `current_database()` and its comment is exactly `quark:sheet:"<d>"`, where `<d>` is an attached database that full-matches `cache_[0-9a-f]{16}`. `target.rs` is consistent with this: `sheet_table` → `cache_hash` joins the same comment to `duckdb_databases()` in `current_database()`, so a sheet listed as `TABLE` always resolves. A real table finds nothing and falls back to itself, as before. The test is `a_users_view_with_a_sheet_comment_stays_a_view`. |
| P3-2 | Fix the stale comments and docs | **Fixed, all 6:** `workbook_attach.rs:1-5` and `:92`, `lockdown.rs:110`, the threat-model SEC-5 patch, `spl24-plan.md:203`, and row #25. |
| P3-3 | Spell the prefix once | **Fixed.** `SHEET_VIEW` is bound as `?` in `datasets()` and used in `workbook.rs` and `target.rs`. `grep quark:sheet` in `src/` finds only the constant. |
| P2-1 doc | Rewrite exit-deviations row #25 and name `USE` of the catalog | **Fixed.** The row describes views over the read-only cache, listed as `TABLE`, and the lost `rowid`, `pragma_storage_info` and `information_schema` type. It names the `USE` alternative and its cost. The Handoff lines (P2-1, P2-2, PRE-1 to PRE-3) were outside the fix brief, so they are still the orchestrator's to write. |

## P3-1: can a user's view still pass as a sheet?

No, on any path I could find. I probed with the crate's DuckDB.
- **Comment names `memory`, `system` or `temp`:** listed as `VIEW`. The name must full-match `cache_[0-9a-f]{16}`, so no built-in catalog qualifies.
- **The workspace's other aliases:** user databases attach as `database_<b64>` (`ids.rs:45`) and join sides as `<schema>_database`, so neither matches the pattern. Their views are also not in `current_database()`, which is enough on its own.
- **A database node:** it opens the user's file as its own database (`engine.rs:147`) and attaches nothing. After lockdown it can attach nothing either (`enable_external_access` is false). So no `cache_` catalog ever exists there, and the review's P7 shape stays a `VIEW`.
- **A user file named `cache_0123456789abcdef.duckdb`:** its own database name matches the pattern. The outer `NOT regexp_full_match(database_name, …)` filter hides all of its tables and views, so the node lists `[]`, both before the fix and after. Nothing is misclassified, but the node shows no datasets. This filter predates T10 (PRE-4 below).
- **Remaining reach:** a workspace whose user `.duckdb` holds a view with the comment `quark:sheet:"cache_<hash>"`, where `<hash>` names a cache attached in the same workspace. The `current_database()` clause keeps that view a `VIEW`.

**Mutants** (in scratch, restored afterwards, and checked against the main tree):

| Mutant | Result |
|--|--|
| M1, the old rule: `CASE WHEN starts_with(v.comment, ?) THEN 'TABLE'` | `a_users_view_with_a_sheet_comment_stays_a_view` **red**: `v` is listed as `"type":"TABLE"`. The golden test stays green. |
| M2: drop `v.database_name = current_database() AND` | Both tests green. The clause is unpinned (P3-A). |

## P2-A. The P3-1 check adds about 0.45 ms to every dataset request

**Where:** `relation/describe.rs:37-42`, the correlated `EXISTS (… duckdb_databases() …)`. `datasets()` runs once in `resolve_query` (`target.rs:61`) on every dataset page, stats and filtered request, and again in `projection.rs:33` for SQL targets. That covers CSV, database, workbook and workspace engines alike.

**Measured:** median of 201 runs, after 20 warm-ups, against the crate's DuckDB (opt-level 3). The probe asserts that every variant lists the same rows.

| Shape | Old (`starts_with`) | Fix (`EXISTS`) | `IN (subquery)` | Rust-side |
|--|--|--|--|--|
| Workbook node, 1 cache × 5 sheets | 0.34 | 0.79 | 0.59 | 0.45 |
| Workbook node, 1 cache × 50 sheets | 0.38 | 0.83 | 0.64 | 0.51 |
| Database-like, 200 views, no caches | 0.47 | 0.94 | 0.70 | 0.51 |
| Workspace-like, 20 caches × 5 sheets + 100 views | 0.54 | 1.05 | 0.79 | 0.77 |

`duckdb_databases()` on its own costs 0.05 ms. The extra cost is the subquery's planning, not the catalog scan.

**Failure scenario:** a CSV or database node's sorted page that took about 3 ms now takes about 3.45 ms (+15%), and so does every page and stats request, on every engine. The engine has no sheets, so this buys it nothing, and it lands on a performance branch. It is not a cap breach that I know of, and I did not run the §9 timing caps.

**Recommended fix (about 15 lines in `datasets()`):** keep the old single query, but return the comment only where `starts_with(comment, ?) AND database_name = current_database()`. Only when some row carries a comment, run `SELECT database_name FROM duckdb_databases() WHERE regexp_full_match(database_name, 'cache_[0-9a-f]{16}')` and mark the matching views `TABLE` in Rust. An engine with no sheet comments pays +0.04 ms, and a workbook node +0.11 ms. If the change should stay in SQL, the uncorrelated `v.comment IN (SELECT ? || '"' || d.database_name || '"' FROM duckdb_databases() d WHERE …)` halves the cost (+0.25 ms). **Ruling needed:** accept +0.45 ms, or take one of these. If one is taken, M1 and the new test still pin the behaviour.

## P3-A. The `current_database()` clause is unpinned

M2 removes it and every test passes. Without the clause, a workspace view that names an attached cache in its comment, such as one in a user's attached `.duckdb`, would list as `TABLE`. `sheet_table` would then find nothing, because its own join keeps `current_database()`, and that view's sorted pages would fail on `rowid`. The trigger needs a crafted file that knows a live cache hash. It has no security reach and breaks only that view. A one-line case in the new test would pin the clause, but it is optional.

## PRE-4 (not T10). A user database named like a cache lists nothing

A database node on `cache_<16 hex>.duckdb` lists `[]`, because `datasets()` filters out every catalog whose name matches the cache pattern, including the node's own. The behaviour is the same before T10. It is low impact and goes in the Handoff's follow-ups.

## Did the fix add anything else wrong?

No. Specifically:
- The `cache_hash` refactor still parses `quark:columnar:"cache_X".main.data` and `quark:sheet:"cache_X"` to `X`, and the 16-hex check is kept.
- `cache_table` still returns `"cache_X".main.data`.
- The raw string and the bound `?` inside the `CASE` behave as before (golden test byte-equal).
- The doc text is accurate.

## Gate

`docs/loop/gate.sh quick workbook_attach cannot_write cannot_reopen cache_seal lockdown deleting_a_workbook_node workbook_node_answers_match_the_copying_node workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb two_workbook_nodes a_users_view_with_a_sheet_comment_stays_a_view`

**GATE PASSED.** fmt, clippy and architecture (11) pass. Tests passed per filter: workbook_attach 4, cannot_write 5, cannot_reopen 1, cache_seal 4, lockdown 20, deleting_a_workbook_node 3, golden 1, footprint 1, two_workbook_nodes 1, a_users_view_with_a_sheet_comment_stays_a_view 1.

## Process note

The worktree is removed with `git worktree remove` and pruned. I deleted its artefacts: the `zz_recheck_probe` and `workbook_node_values` binaries, the test-lib binary and their fingerprints. Other workers' old `zz_*` probe binaries are still in `target/debug/deps`, and I left them alone. The main tree's `git status` is as I found it, plus this report.
