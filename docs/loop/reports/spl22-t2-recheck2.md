# SPL-22 T2 second recheck (aliased star)

Worker: `spl22-t2-recheck2`, 2026-12-12. Read: `spl22-t2-recheck.md` (P1-1), ledger L91, `spl22-t2-fix2.md`, and the uncommitted diff (not `docs/loop`). Both fix2 files match the fix2 report's SHA-256 values, before and after every mutation.

**Verdict: ship.** P1-1 is fixed and guarded. The hunt found no other STAR or select-list shape that the classifier accepts besides a plain `*`. Gate is green. No P0, P1 or P2 findings.

## P1-1 check

`plain_star` now requires `alias == ""` (`projection/expressions.rs:11`). It now pins every STAR field that DuckDB 1.5.4 serializes, except `query_location`: `alias`, `relation_name`, `columns`, `expr`, `exclude_list`, `replace_list`, `qualified_exclude_list` and `rename_list`.

| Mutation (restored after, hash checked) | Result |
|--|--|
| delete `&& expr["alias"] == ""` | `aliased_star_as_rowid_…` and `aliased_star_without_as_…` **fail** at `cell_edit_routes.rs:297` (page parity: wrong rows). The other 8 pass. `* AS "RowID"` still passes: fix2 already says it was generic before the fix, so it is a guard, not a red repro. |
| delete `&& expr["relation_name"] == ""` (extra) | `modified_stars_…` **fails** at `:299` (route assertion, `s.*`) |

## Hunt (DuckDB 1.5.4 via `json_serialize_sql`, plus original-vs-rewritten SQL run by hand)

The only way in is a top-level select-list item that passes `plain_star`. `row_wise` rejects class `STAR` at any depth, along with `LAMBDA`, `OPERATOR_UNPACK`, `ARRAY_EXTRACT` and `STRUCT_EXTRACT`.

- **Modifiers.** `COLUMNS('re')`, `COLUMNS([..])`, `COLUMNS(*)`, `COLUMNS(c -> …)`, `COLUMNS(lambda c: …)`: STAR with `columns=true`, rejected. `*COLUMNS(*)`: OPERATOR_UNPACK, rejected. `EXCLUDE`, `REPLACE` and `RENAME`: non-empty lists, rejected. `t.*` and `s.*`: `relation_name` is set, rejected. `* LIKE`, `ILIKE`, `NOT LIKE`, `SIMILAR TO` and `GLOB`: a FUNCTION with a STAR child, rejected. `* AS x` and `*x`: alias, rejected.
- **Star inside an expression.** `concat(*)`, `hash(*)`, `struct_pack(*)`, `row(*)`, `[*]` and `{'a': *}` parse as zero-argument functions: no star expands, so nothing reaches `rowid`. `coalesce(*)`, `*::T`, `* + 1`, `CASE … THEN *`, `* IS NULL` and `k IN (*)` carry a STAR child, so they are rejected (and they fail to bind anyway).
- **Items that shadow `rowid` next to a star.** Only an explicit alias, a `COLUMN_REF` ending in `rowid`, `s.*` over a struct, or `unnest(struct)` gives the auto-name `rowid`. All four are rejected. `unnest` is listed only as a `table` function, so `scalar_functions` fails it. That also keeps out row-multiplying `unnest(list)`. `s['rowid']`, `(s).rowid` and `struct_extract(s,'rowid')` take the expression text as their name and are rejected OPERATORs or harmless FUNCTIONs. `'rowid'` is named `'rowid'`, with quotes.
- **Name de-duplication.** Cache columns `rowid_1` and `rowid_2` under `SELECT *, *` and `SELECT a, *, a`: the injected copies become `rowid`/`rowid_3`, and the user's names (`rowid_1_1`, `rowid_2_1`, `a_1`) and the values outer levels bind to are the same as in the original. When a top-level star is followed by more items, `rowid` is not the last column, so `roundtrip::preserves` sends the query generic (conservative).
- **`rowid` as a table alias.** `SELECT rowid.k FROM (…) AS rowid`, nested too, binds the same in the original and the rewritten SQL.

## Gate (rustup PATH, `CARGO_INCREMENTAL=0`, debug, locked)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick` with fix2's 10 filters (8 earlier + `aliased_star` + `modified_stars`) | **GATE PASSED**: fmt, clippy, architecture (11), 8 filters with 1 test each, `aliased_star` 3, `modified_stars` 1 |
| `--test macro_routes --test sort_positions` | 7 + 2 passed |
| late-row 2M guard (`--ignored`) | 1 passed, 7.84 s |
| `uv run pytest tests/test_ci_supply_chain.py -q` | 58 passed |
| `git diff --check` | clean |

## Rest of the diff

Fix2 changed only `expressions.rs` and `cell_edit_routes.rs`. The CI step, the width-guard pytest and the perf_acceptance changes are the ones the first recheck verified. Reread them now: no change of concern.

## Hygiene

I made two mutations, both to `expressions.rs`, and restored it from a backup each time (SHA-256 `d5188c82…`). I deleted the 1.1 GiB `target/tmp/dedupe-acceptance` fixture and the scratch probes. Apart from this report, no repo file changed.
