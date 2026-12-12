# SPL-24 T2 recheck

Worker `spl24-t2-recheck`, 2026-12-12. Brief `docs/loop/briefs/spl24-t2-recheck.md`. Scope: the uncommitted diff outside `docs/loop`, plus the untracked tests. Checked against review P1-1, ledger L107 and `spl24-t2-fix.md`.

**Verdict: `ship`.** P1-1 is fixed as L107 rules. Nothing new is wrong. One P3 below, not blocking.

## P1-1: fixed

- **Code.** `builder.rs:233-237`: when `request.sorts` and `request.dedupe_columns` are both empty, `display` is `SELECT * FROM (SELECT * FROM {display_table}{where_shown})`. Every other request keeps `SELECT {select} FROM {display_relation}{order}`. `ordered`, `page` and `kept` are untouched, so the rowid route still fetches late.
- **No other request changes.** `sorts::terms` returns one term per entry in `request.sorts`, so `request.sorts.is_empty()` is the same test as `orders.is_empty()`. Before this fix, an unsorted, undeduped request on the plain branch built `SELECT * FROM (SELECT * FROM {display_table}{where_shown})` with no order. That is the same string the new branch builds, so the uncached and unfiltered paths give identical SQL. The only request whose display changes is the new filtered rowid route, which is the one P1-1 is about.
- **Dataset and `/sql`.** A probe returned:
  - dataset: `SELECT * FROM (SELECT * FROM "main"."t" WHERE "qty" > 10)`
  - `/sql`: `SELECT * FROM (SELECT * FROM (SELECT * FROM main.t) WHERE "qty" > 10)`

  Neither has `row_number`. These are the plain, pre-T2 and Python shapes.
- **Sorted and deduped requests.** They still return the numbered display. The new test asserts this for all three targets, and the second mutation below confirms that the assertion can fail.
- **Saved-View timing probe.** Debug build, median of 5. Setup: a 2M-row cached View, filtered `qty > 10` on the dataset. The returned SQL was saved as an SQL View and filtered again with `price > 100`. Each run had a distinct no-op `id > -k` filter, so no run was served from a result table.

  | SQL of the saved View | Page 1 | Page 5,001 |
  |--|--:|--:|
  | Returned by the fix (identical to the pre-T2 plain shape) | 6.8 ms | 5.4 ms |
  | T2 numbered shape (the P1-1 string) | 61.8 ms | 94.6 ms |

  The plain figure is back: about 9× and 17× faster than the numbered shape.
  - The machine is slower than during the review: the numbered shape took 46.5 → 61.8 ms and 69.3 → 94.6 ms.
  - The plain page-1 median includes one cold 16 ms run. The other four runs took 4.4 to 7.1 ms.
  - The two shapes are the same SQL string, so their cost is the same by construction.

## Mutation: done in a scratch worktree, which was then removed

Setup: a detached worktree at HEAD, with the T2 diff applied and the untracked tests copied in. It shared the main `target/` dir.

1. **The fix's own mutation.** `display` was set back to `format!("SELECT {select} FROM {display_relation}{order}")`.
   - Result: `filtered_unsorted_pages_return_plain_display_sql` **FAILED**. Left was the numbered SQL with `row_number() OVER ()`, `EXCLUDE ("__quark_position")` and `ORDER BY "__quark_position" ASC`. Right was the plain SQL.
   - The other three tests in `late_rowid_fetch` stayed green.
2. **An extra mutation.** The condition was cut to `request.dedupe_columns.is_empty()`, dropping the sorts half.
   - Result: the same test **FAILED** at `late_rowid_fetch.rs:220`, the check that sorted requests keep their numbering.

The probe file lived only in the worktree. The worktree was removed with `git worktree remove --force`, then `git worktree prune`. `git worktree list` no longer shows it, and the scratchpad is empty. The main checkout was not edited apart from this report.

## Findings

### P3-1. `build_with_rowid` sits exactly at the 250-line cap, with its blank-line separators removed

`builder.rs` is 250 lines. The fix removed the blank lines before the dedupe check (line 163) and before the `where_sql` split (line 172). The file still reads fine, but `build_with_rowid` is now a solid block of about 110 lines. The next change to this file will hit the cap again and have no slack left.

**Suggestion, not needed for this task.** Move the filter fold (lines 146-162, the `folded` loop) into a `filters::fold(…)` helper beside `sorts.rs` and `dedupe.rs`, then restore the blank lines. Do this when the file is next touched.

No other new issues:
- The fix touched only `builder.rs` and `tests/late_rowid_fetch.rs`.
- The new test's expected strings, row checks (all 100 rows against `LIMIT 100 OFFSET n` on the returned SQL) and numbered-display checks are sound.
- The test runs on a 3k-row fixture and takes about 0.07 s.

## Gate (the fix report's gate list)

```sh
docs/loop/gate.sh quick late_fetched_pages_return fetch_late keep_the_plain_path filtered_unsorted_pages_return_plain_display_sql
cargo test -p quark-core --locked --test late_rowid_fetch --test source_null_fractions --test sort_stats --test deferred_fractions
QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance filtered_deep_page_costs_the_same_at_8_and_52_columns -- --nocapture --test-threads 1
```

- Quick gate: **GATE PASSED**. It covers fmt, workspace clippy `-D warnings`, the architecture tests, and all 4 filters.
- Four binaries: **19 passed**. Deferred fractions 10, late rowid fetch 4, sort stats 2, source null fractions 3.
- Width ratio: **ok**.
  - Dataset: 4.23 → 6.64 ms, within 16.93 ms.
  - `/sql`: 4.68 → 7.33 ms, within 18.73 ms.
