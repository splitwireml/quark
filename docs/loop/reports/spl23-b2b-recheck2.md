# SPL-23 batch 2b, import memory: recheck round 2

Worker `spl23-b2b-recheck2` (Claude), the same reviewer role as `spl23-b2b-recheck1.md`, run as a fresh instance. Brief: `docs/loop/briefs/spl23-b2b-recheck2.md`. Binding: L53, L54 and L55. Read-only. Nothing committed.

**Verdict: `ship`.** N1, N2, N3 and N4 are fixed, and I measured each fix again:
- The 8-sheet and 4-sheet repros now answer 422 at 1.31 GiB of footprint.
- The duplicate `r` now answers 400, where it used to panic.

Every path that imports a workbook goes through `import_workbook`, so each import gets one budget. I found no path that resets or splits the budget inside one import.

I found one new item, N5, for the SPL-24 watch item in L55. It is P1 in severity but outside this batch. Separate imports do add to the footprint: each live workbook node holds about 0.25 to 0.5 GiB. Five 3.6 KB uploads, each confirmed in its own request, passed 2.5 GiB. Deleting the nodes releases that memory, so this is retention by live engines, not a leak. This batch didn't cause it, and the per-import budget holds. I also found one pre-existing disk item, N6 (P2).

| Finding | Status |
|--|--|
| N1 (P1), the per-sheet budget lets a workbook with many sheets pass 2.5 GiB | **fixed** |
| N2 (P2), a duplicate `r` on `<c>` gets past the row check | **fixed** |
| P2-2 / N3 (P2), SEC-18 is out of date | **fixed**. I'd add N5's numbers to its watch item; that doesn't block shipping. |
| N4 (nit), the 422 doesn't name the sheet, and it hardcodes "256 MiB" | **fixed** |
| P2-1, unchecked row arithmetic | **fixed**: the last gap was N2 |
| P2-3, numeric cells formatted twice | left for SPL-24 under L53, not rechecked |
| **N5 (new; P1 for SPL-24, out of scope here)**: each live workbook node keeps its sheets in memory, so five small uploads pass 2.5 GiB | open, goes to SPL-24 |
| **N6 (new, P2, pre-existing)**: deleting a workbook node leaves its cache file on disk | open, goes to SPL-24 |

## Setup

- I used the debug `target/debug/quark-dev-server`, built from this tree with `cargo build -p quark-core --bin quark-dev-server --locked`. Each run used a fresh data directory.
- The server ran under `/usr/bin/time -l`. A watchdog polled `footprint -p <pid> -f bytes` every 0.2 s and killed the server above 2,684,354,560 bytes (2.5 GiB).
- "Peak footprint" is the `peak memory footprint` line from `time -l`. "cur" is the watchdog's last sample after a step.
- Uploads went to `/api/nodes/upload`. Confirms went to `/api/nodes/upload/{id}/confirm`.
- The inputs had the same shape as in recheck 1:
  - one shared string of 1 MiB − 64 bytes;
  - a 32-column inline header;
  - N rows of 32 shared references in each sheet.
- `s8` has 8 rows in each sheet, which is 256 MiB − 16 KiB of text per sheet.

## 1. The repros, rerun

| Repro | File | Confirm | Time | Peak RSS | Peak footprint | Disk |
|--|--:|--|--:|--:|--:|--:|
| 1 sheet, just under the budget (baseline) | 3.6 KB | **200** | 2.9 s | 1.34 GiB | **1.31 GiB** | 781 MB |
| **N1: 8 sheets**, all confirmed | 11.1 KB | **422**, names “S2” | 2.5 s | 1.34 GiB | **1.31 GiB** | upload only |
| **N1: 4 sheets**, all confirmed | 6.8 KB | **422**, names “S2” | 2.2 s | 1.34 GiB | **1.31 GiB** | upload only |
| 8 sheets × 1 row, 256 MiB − 16 KiB **in total** | 7.1 KB | **200** | 2.4 s | 1.23 GiB | **1.09 GiB** | 430 MB |
| **N2**: `<c r="A2" r="A99999999999">` | 2.1 KB | **400** | 0.0 s | 0.03 GiB | 0.01 GiB | — |

- The watchdog never fired on these runs.
- The 8-sheet repro went from 2.88 GiB (killed by the watchdog) to 1.31 GiB, which matches fix3's figure.
- The new row shows that a total spread across many sheets still imports when it is just under the budget.
- The 422 text reads:
  > Sheet “S2” takes this import past the cell text Quark can import from a workbook (256 MiB). Save it as CSV and import that instead.

  It names the sheet, and the MiB figure comes from `CELL_TEXT >> 20` (N4).
- The N2 answer is `Could not open source: position 9: duplicated attribute, previous declaration at position 2`. It no longer panics at `calamine …/xlsx/mod.rs:2853`.
- The new `attribute()` helper in `cells.rs` reads `<c r>`, `<row r>` and `dimension ref` through quick-xml's checked `attributes()`, so a duplicate on any of the three is refused. I probed only `<c>`; the other two use the same helper.
- A 400 is a reasonable answer for a malformed file. fix3 left 400 versus 422 for the orchestrator to rule on. I see no reason to change it.

## 2. Can anything reset or split the per-import budget?

I read the code first:
- `import_workbook` is the only caller of `stage_sheet`, through `build`.
- `import_workbook`'s only caller is `mount/workbook.rs` `ready_cache`.
- `ready_cache` serves `open_node` (confirming and reopening a node), `attach_sheet` and `mount` (workspaces).
- Each call imports the source's full sheet list against one `CELL_TEXT`.
- `IMPORTING` makes imports run one at a time.

So no path resets the budget **within** one import. Each item the brief named starts a new import, and I measured each:

| Path | What happens | Measured |
|--|--|--|
| **Confirming sheets in separate requests** | A 422 hands the stage back (`restore_pending_workbook`), so the same upload can be confirmed again with fewer sheets. A 200 uses up the stage, so a second sheet needs a second upload. Each confirm is a new import with a fresh budget, one at a time. | `s8` all sheets → 422, then `["S1"]` on the same stage → 200. Then three new uploads of `s8`, confirmed `["S2"]`, `["S3"]` and `["S4"]` → 200 each. Footprint after each: 1.25, 0.84, 1.33, 1.59, **2.01 GiB**; peak 2.01 GiB. |
| **Reopening a node** | `ready_cache` finds the cache ready, so nothing is imported. | `GET /api/nodes/{id}/datasets` → 200, no change in footprint. |
| **Cache rebuilds** | Engines open lazily. A missing cache is imported again on first use, against a fresh budget for each source, one at a time. | I restarted the server with `cache/` deleted, then opened the 4 nodes in turn. Footprint after each: 1.05, 1.20, 1.79, **2.24 GiB**; disk 3.1 GB. |
| **Workspace mounts** | `mount` goes through the same `ready_cache`, then *attaches* the cache file without copying it. | Read only, not probed: it uses the same import path and budget. |

### Two or more imports in a row (the SPL-24 watch item)

I ran 1-sheet imports just under the budget (`s1`, 3.6 KB), each uploaded and confirmed in its own request:

| Import # | Nodes kept: footprint after | Nodes deleted after each: footprint after |
|--:|--:|--:|
| 1 | 1.05 GiB (peak 1.31) | 1.05 GiB (peak 1.31) |
| 2 | 1.47 GiB (peak 1.59) | 0.84 GiB (peak 1.59) |
| 3 | 1.99 GiB (peak 2.10) | 1.50 GiB (peak 1.86) |
| 4 | 2.27 GiB (peak 2.36) | 1.50 GiB |
| 5 | **killed by the watchdog at 2.54 GiB** | 1.50 GiB |
| 6–7 | — | 1.50 GiB (overall peak 1.86 GiB) |

Two imports in a row peak at 1.59 GiB. A 422 followed by a 200 in the same server peaks at 1.83 GiB.

### N5 (new; P1 for SPL-24, outside b2b). Each live workbook node holds its sheets in memory, so the process grows with the number of nodes

**Where.** `mount/workbook.rs` `open_node` copies every sheet from the cache into an in-memory DuckDB connection (`CREATE TABLE main.{sheet} AS SELECT * FROM {alias}…`). The node's engine keeps that connection open for as long as the node exists. This code predates the batch and isn't in the diff.

**Failure scenario.**
- Upload the same 3.6 KB workbook 5 times, and confirm each upload in its own request.
- Every import stays under its budget and answers 200.
- On the fifth confirm, the server goes past 2.5 GiB and is killed. The client gets no response.

**Why it's retention, not a leak.** When I deleted each node after its confirm, the footprint levelled off at 1.50 GiB, with a peak of 1.86 GiB, through 7 imports. That points to live engines holding the memory, not dirty heap from the imports. The link to the in-memory copy is my reading of the code; I didn't profile it.

**Status.** This answers L55's watch item: separate imports *do* grow the footprint, by about 0.25 to 0.5 GiB for each live node at this budget. That is real retention, held by the in-memory copy each live node keeps. The per-import budget does what L55 asked. The process-wide bound is SPL-24's to decide. Options:
- attach the cache read-only for nodes as well, as workspaces already do;
- or cap the total held by open engines, or close idle engines.

Suggestion: put these numbers into SEC-18's watch-item line.

### N6 (new, P2, pre-existing). Deleting a workbook node leaves its cache file on disk

**Where.** In `sources.rs`, node deletion removes the cache only through `import_job(&source)`. `scan_expression` returns `None` for `.xlsx`, so a workbook's cache file is never removed. Eviction (`columnar.rs`, `CACHE_CAP` 10 GiB) runs only from the columnar worker, so workbook imports never trigger it.

**Failure scenario.** In the 7-import run, each node was deleted right after its confirm. Disk use still grew by about 780 MB per import, to 5.4 GB. SEC-18's "the budget caps every import there" holds for each import, not cumulatively.

**Fix (SPL-24).** Remove the workbook's cache when its last source goes. A workbook's key is `workbook_key(path, sheets)`, so `uses_cache` has to compare that key. Alternatively, run `evict` after a workbook import.

## 3. Is there anything new in the diff since recheck 1?

I read the whole diff: fix3's changes in `workbook.rs`, `rows.rs`, `text.rs`, `cells.rs`, `workbook_import.rs`, `state.rs`, the tests and SEC-18.

- `build` threads `&mut cell_text` through every `stage_sheet`, and `stage_sheet_within` writes `rows.remaining_text` back when a sheet finishes. On an error, nothing is written back, and the import fails anyway. That's correct.
- `count_cell_text` charges each cell before it is cloned. Lookahead is charged once, when it is first read. That is unchanged from recheck 1.
- `open_failed` checks `downcast_ref::<SheetTextTooLarge>()` before `is::<WorkbookTooLarge>()`. The context-wrapped error still matches `WorkbookTooLarge` for existing checks, and the SEC-3 messages are unchanged.
- No test was weakened:
  - the edits to existing tests only add the budget argument, through `whole_budget()`;
  - `an_over_budget_sheet_is_a_422_that_asks_for_csv` now checks for “Sheet1”, which is stricter;
  - the new `the_cell_text_budget_spans_every_sheet_of_one_import` and `a_duplicate_cell_reference_is_rejected_without_a_panic` both pass in the full run.
- The new `ole_workbook_upload_is_422_and_leaves_no_node` in `features/workbooks/tests.rs` belongs to the earlier SEC-3 work. It passes.
- I checked SEC-18 against my measurements, and it matches them: 1.32 GiB just under the budget, 0.98 GiB for a single-sheet rejection, and 1.32 GiB for the 8-sheet 422. "A rejected import leaves only its upload" is also correct, because the stage is kept for a retry. fix3's report said the upload is deleted, which is wrong, but the threat model has it right.
- Nit: the gate filter list in `spl23-b2b-tests.md` predates `the_cell_text_budget_spans`, so the quick gate below doesn't run that test. The full run does.

## Gates (run by me, after the probes)

```
docs/loop/gate.sh quick workbook::tests::memory:: the_import_connection_limits_duckdb_memory ole_workbook_upload_is_422 workbook_check oversized_workbook
```

Result: **`== GATE PASSED`**.
- fmt and clippy passed.
- Architecture: 11/11.
- Filtered tests:

| Filter | Passed |
|--|--:|
| `memory::` | 16 |
| `memory_limit` | 1 |
| `ole` | 1 |
| `workbook_check` | 26 |
| `oversized_workbook` | 3 |

`CARGO_INCREMENTAL=0 cargo test -p quark-core --locked` exited 0: **561 passed, 0 failed**, and the 17 `perf_acceptance` tests were ignored.
- Lib: 512.
- Second unittest target: 4.
- Integration tests:

| Target | Passed |
|--|--:|
| architecture | 11 |
| cache_property | 2 |
| cancellation | 4 |
| dev_server | 2 |
| engine_version | 1 |
| odd_names | 2 |
| read_pool | 5 |
| sort_collations | 2 |
| sort_positions | 2 |
| sort_sql_relations | 2 |
| sort_stats | 2 |
| sort_ties | 5 |
| time_zones | 5 |

## Notes

- The generator (`mk.py`), the harness (`run.py`), the inputs and the logs were in my session scratchpad. All are deleted after this report.
- Each run's data directory was deleted when its run ended. Disk use peaked at about 5.4 GB, during the 7-import run.
- No servers are left running.
- The only repo file I wrote is this report. The other writes were the debug build and test artifacts in `target/`.
