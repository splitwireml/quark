# SPL-22 T2 recheck

Worker: `spl22-t2-recheck`, 2026-12-12. Read: review report, ledger L90, fix report, the uncommitted diff (not `docs/loop`). The five files in the fix report match its SHA-256 values, and they still matched after every mutation was restored.

**Verdict: fix.** P2-1, P2-2 and P2-4 are fixed, and each new guard fails when its fix is removed. But the P2-2 fix opens a new route: a star with an alias. **P1-1** below gives wrong rows on the rowid route. It is a one-line fix.

## Findings

**P1-1: the P2-2 fix lets a star with an alias, such as `* AS rowid`, take the rowid route, and that returns wrong rows.**

Before the fix, `row_wise` checked a STAR's `alias` before its class, so `* AS rowid` stayed generic. Now `source()` accepts `plain_star(expr) || row_wise(...)`, and `plain_star` never checks `alias`. DuckDB parses `* AS rowid`, `*rowid` and `* AS "RowID"` as a plain STAR with `alias: "rowid"`. That alias renames *every* column the star expands to `rowid`, including the carried cache `rowid`. A level that holds a star gets no pushed `rowid` (`carry_position`). So the `rowid` that the next level up carries binds to the first expanded column, which is the dataset's first column, not the cache position. `roundtrip::preserves` lets it through whenever that column is a `BIGINT`: the last column is named `rowid` and has type `BIGINT`, and the visible columns match.

*Failure scenario, run through the engine:* the cache is `k = 2999 - i` (BIGINT, first column), with `grp` and `price = i`, behind a `quark:columnar` View `main.d`. The View SQL is

```sql
SELECT "rowid_1" AS grp, "rowid_2" AS price, n
FROM (SELECT * AS rowid, row_number() OVER () AS n FROM (SELECT * FROM main.d) AS s) AS x
```

- With dedupe on `grp`, the rowid route is taken (`WHERE rowid IN (`) and returns each group's **last** row: grp 0 → price 2946, n 2947. The numbering path returns the first row: grp 0 → price 0, n 1.
- With no sort, the pages are completely different.
- A sort-only request on `grp` stays generic, but its ties still break in reverse order.
- The same View with a plain `*` (control) takes the route and matches.
- With P2-2 reverted to the pre-fix code, this input stays generic. So the fix introduced it.

Only hand-written SQL can reach it; the UI never writes an aliased star. But the rows are silently wrong, and this is exactly the "input the review's equivalence doesn't cover" case the brief asks about.

*Fix:* add `&& expr["alias"] == ""` to `plain_star` (`projection/expressions.rs`). I checked this as a temporary mutation, then restored the file. All three spellings (`* AS rowid`, `*rowid`, `* AS "RowID"`) went generic, and all 7 `cell_edit_routes` tests passed. `plain_star` also guards the `BASE_TABLE` arm and `carry_position`. The change only narrows both, so `* AS x` directly over the dataset goes generic. That is conservative and the UI never writes it. Add these three spellings to `pattern_stars_stay_generic_but_select_list_stars_take_the_rowid_route`, or as a sibling test, as negative route checks. Gate with the 8 filters below, plus `macro_routes` and `sort_positions`, which use the `BASE_TABLE` arm.

No other new acceptance found. I dumped `json_serialize_sql` for every star form on DuckDB 1.5.4: `t.*`, `EXCLUDE`, `REPLACE`, `RENAME`, `COLUMNS(...)`, `*COLUMNS(*)` (OPERATOR_UNPACK), `* LIKE`, `struct_pack(*)` and `[*]`. Every one either fails `plain_star`, or never reaches `row_wise` as a STAR child (`f(*)` and `[*]` have empty `children`). `alias` is the only STAR field that `plain_star` doesn't pin.

## Fix verification

| Item | Fixed? | Mutation (restored after) | Result |
|--|--|--|--|
| P2-1 late edit | yes: `a_late_edited_row_wins_its_group_and_matches_numbering_at_2m_rows` edits row 1,999,000 and asserts parity and `id` 1,998,999 | rewrite to `CASE WHEN rowid >= 122880 THEN rowid + 2 ELSE rowid + 1 END` | late guard **fails** (fast route kept `id` 1,998,998, grp 37). The early `an_edited_row_that_wins_its_group_is_kept_at_2m_rows` still **passes**, so only the new guard catches it. |
| P2-2 pattern stars | yes, for `~~`, `~~*` and `regexp_full_match` | moved STAR acceptance back into `row_wise` (the pre-fix code) | `pattern_stars_…` **fails** at line 256 (`* LIKE`); the other 6 pass |
| P2-4 CI filter | yes: the step's `run:` is pinned, and the guard counts at least 6 `^fn …the_same_at_8_and_52_columns(` definitions, with rename controls | renamed the `sorted.rs` width case | `test_width_ratios_run_only_on_macos_core` **fails** (5 found); restored, 58 passed |

## Gate (this worker, rustup PATH, `CARGO_INCREMENTAL=0`, debug)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick` with the fix report's 8 filters | **GATE PASSED**: fmt, clippy, 11 architecture tests, each filter ran 1 test and it passed |
| late-row 2M guard (`--ignored`) | 1 passed, 7.72 s |
| `uv run pytest tests/test_ci_supply_chain.py -q` | 58 passed |

## Notes (no action)

- The P2-1 guard is `#[ignore]`d (it needs the 2M sources), like SPL-13's parity case, so CI never runs it. It guards local runs and gates only.
- The P2-4 regex counts `fn` definitions at column 0 only. A width case that was `#[ignore]`d or written as `pub fn` would be miscounted. Neither happens today.
- P2-3 stays in the Handoff, per L90.

## Hygiene

Every mutation and probe was applied to a backed-up repo file, then restored from the backup, and the SHA-256 checked against the fix report. The probes were temporary tests appended to `cell_edit_routes.rs`. The 1.1 GiB `target/tmp/dedupe-acceptance` fixture and the scratch files were deleted. No repo file changed apart from this report.
