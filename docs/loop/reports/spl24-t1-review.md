# SPL-24 T1 review: rowid-route pages skip NULL-free source columns

spl24-t1-review, 2026-12-12. Brief `docs/loop/briefs/spl24-t1-review.md`. Scope: the uncommitted diff outside `docs/loop`: `stats.rs`, its two unit-test files, `source_null_fractions.rs`, `perf_acceptance/{main,sorted}.rs` and `test_ci_supply_chain.py`.

**Verdict: `fix`.** There is no P0 or P1. The production change is correct (§1). Three P2s remain. Two are cheap test fixes. The third needs a ruling from the orchestrator: T1 already ships part of T9.

## Findings

### P2-1. T1 also defers null fractions on large undeduped sorted pages. That is T9's behaviour, and it is untested and unreported.

`stats.rs:57` takes SPL-22 T4's pending path when three things hold: there is a `source`, `source.total_rows > 100_000`, and `built.kept` is set. For an undeduped sorted rowid page, `builder.rs:180` makes `plain` false and `dedupe::cached` sets `kept`. Before T1, `source` was `None` there. Now it is `Some`, so these pages count their rows, return `null_fraction: null` for nullable columns, and leave the measuring to the follow-up.

- **Failure scenario.** Take the 2M-row NULL fixture's first page, sorted by `grp`, not deduped. Before T1 it returned inline fractions (`grp=0.05022`, …) in 132 to 160 ms at 52 columns. After T1 it returns `grp=null, price=null, … id=0.0, sku=0.0` in 8.8 ms (probe below). Any client or parity test that expects inline fractions on an undeduped page with more than 100k rows now gets `null`. Python still returns them inline.
- **Why it isn't worse.** The behaviour is the one L105 Q5 approved for T9, with the same bounds (L83: target > 100k, > 100 kept). I checked three things:
  - The frontend handles it generically. `App.svelte:2720` fires `/sql/null-fractions` whenever any column is pending.
  - The follow-up's stats key matches the page's for undeduped requests (`service.rs:72-83` vs `:207-220`: `lead + built.params` on both sides), so the follow-up's exact entry replaces the pending one.
  - `deferred_fractions` stays green.
- **What's missing.**
  - No T1 test covers pending plus follow-up exactness for an undeduped request.
  - The code report doesn't mention it.
  - T9's planned red tests ("SPL-22 T4's, for undeduped requests") and its perf case (the 52-column NULL-fixture page ≤ 30 ms) will already be green for sorted pages. Only unsorted filtered pages remain for T9, and those need T2's late rowid fetch first.
- **Fix.** Record a ledger ruling: either accept the deferral into T1 or gate it out until T9. If it's accepted, add one test: an undeduped sorted page over more than 100k rows with NULLs returns pending fractions, and `/sql/null-fractions` fills them with the exact values. Also re-scope T9's brief to unsorted pages only.

### P2-2. The redefinition guard test is vacuous: its View never takes the rowid route.

`source_null_fractions.rs:131` uses `SELECT id, k, n, NULLIF(price, 0) AS price FROM main.t`. `projection.rs::source` admits a top-level `BASE_TABLE` only with a single plain `*`, so this SQL gets `rowid_table = None`. With no source, every column is measured, and the test is green whatever T1 does. My probe confirmed it: the sorted engine for this exact SQL ran **0** source profiles, while every subquery-shaped View ran 1.

- **Failure scenario.** Suppose a later change keyed the source profile on the raw cache table instead of the projected SQL. That is the very regression the brief asked this guard to catch, and the test would stay green.
- **Fix.** Use the UI's mutation shape, `SELECT id, k, n, NULLIF(price, 0) AS price FROM (SELECT * FROM main.t) AS mutation_source`. Also assert that a source profile ran (a QueryLog query starting `SELECT count(*), count(`), so the guard can't go vacuous again. I ran that shape, and same-name `CASE … AS id` redefinitions, through the T1 code: both are correctly measured (§1).

### P2-3. No test catches the source profile rerunning on every request (brief check 3).

All four changed counter assertions make their second request with the **same** page-stats key: a different page, a different sort direction (the undeduped stats key ignores sorts), or the same request. `stats.rs:26` returns early on that hit before the source block runs, so a source cache that never hits goes unseen.

- **Mutation check.** In a scratch worktree I replaced `engine.stats().insert(source_key, …)` with a no-op, so the source profile reran on every page-stats miss. `cargo test -p quark-core --locked --no-fail-fast` stayed green, including the lib tests (556), `source_null_fractions`, `sort_stats` and `deferred_fractions`. The only failure was my own probe file's missing purpose line in `architecture.rs`.
- **Failure scenario.** A refactor changes `source_key` per request, or drops the insert. Every first page with a new filter then pays the full source profile, up to 118 ms at 52 columns on the 2M NULL fixture, on top of its own stats. CI stays green. The width case wouldn't catch it either on the no-NULL fixtures, because `count(col)` there is answered from DuckDB's statistics (see §2).
- **Fix.** In one counter test, e.g. `sort_change_reuses_stats`, make a further request with a **different filter** and assert the count is 3, not 4. Or, in `source_null_fractions.rs`, request two different filters on one engine and assert exactly one `SELECT count(*), count(` query in the QueryLog.

### P3-1. Drop `_request` instead of renaming it.

`stats::load` no longer reads the request. An `_`-prefixed parameter is dead API that every caller still has to pass. Removing it touches two call sites in `service.rs` (`:134`, `:217`). The brief kept the code worker inside `stats.rs`, which is why it stayed. The fix worker should remove it.

### P3-2. The one-off source profile scales with the whole source, not the filter.

The profile is `count(col)` over every column of the unfiltered source, once per engine. On NULL-free columns DuckDB answers it from statistics, almost free. On nullable columns it is a full scan: about 110 ms at 52 columns and 2M rows, so roughly 5 s on a 100M-row NULL-heavy database table.

Before T1, a very selective filter (≤ 100 matches) on such a table paid only the filtered scan. Now its first sorted page also pays the full profile once. Deduped pages have had the same cliff since SPL-22, and it is one-off per engine. Nothing to fix for T1; it belongs in the plan's notes if large database nodes come into scope.

## 1. Correctness

**Can a column be NULL in the page while its source fraction is 0.0? No, not on any route T1 reaches.**

- The source is profiled over `resolved.rowid_table`. For `/sql` that is the **projected** SQL, with every row-wise replacement, formula and cell-edit expression carried through (`projection.rs::cached`). Its cache key is `stats_key(<that SQL>, [])`, so every distinct View, edit or formula stack gets its own profile.
- Non-row-wise shapes get no `rowid_table` and are measured as before: joins, GROUP BY, WHERE, QUALIFY, CTEs, samples, volatile or non-`CONSISTENT` functions, and top-level column lists.
- Filters, sorts and pagination only select rows, so they can't add NULLs.

Differential probe (scratch, deleted): fractions from a sorted page (T1 path) were compared with an unsorted page on a fresh engine (no source, every column measured). Fixture: 1,000 rows, cached View, 4 filters (none; `<800`; `>=990`; `=4 OR =5`). Every target was identical:
- the plain View;
- `NULLIF(k,3) AS kk` (formula);
- `CASE … THEN NULL ELSE id END AS id` (same-name replacement);
- `k // (k-k) AS k` (division by zero gives NULL);
- a cell edit `CASE WHEN "__quark_row_number" = 5 THEN NULL …`;
- a cell edit stacked over `NULLIF(price,0) AS price`;
- `TRY_CAST(s AS INTEGER) AS s`;
- `nullif` two Views deep;
- the dataset route on the cached View;
- the dataset route on a physical `TABLE`, which is newly reached: `"TABLE" if !dedupe`.

Every subquery-shaped target ran exactly one source profile.

**Invalidation.** The stats cache is per engine.
- The newly reached `TABLE` route only exists on database nodes. Those are attached `READ_ONLY` (`engine.rs:138`, `mount.rs:88/176`), and DuckDB's file lock stops another process writing them while the engine is open.
- Cached Views point at a content-hashed `cache_<hash>` table, so a new version is a new key.
- Catalog changes (a new source, a remount) open a new engine, which starts with an empty cache.
- A live flat file that changes while it's still uncached has no `rowid_table`.

The page-stats and result caches already make these same assumptions. So T1 adds no staleness class.

## 2. Cold cost (debug, idle, interleaved medians of 9; stats cache cleared before every cold run; fresh filter each run)

These were measured in a scratch worktree sharing `target/`: once with the T1 diff, once with the `stats.rs` hunk reverted. Each is the first page sorted by `grp`, not deduped, on the 2M fixtures.

| Fixture | Route | Before 8 / 52 (ms) | After 8 / 52 (ms) |
|--|--|--:|--:|
| no NULLs, cold | dataset | 12.08 / 103.72 | 5.26 / 7.59 |
| no NULLs, cold | `/sql` | 12.16 / 104.01 | 5.95 / 8.66 |
| no NULLs, warm | dataset | 11.60 / 101.43 | 4.82 / 6.85 |
| no NULLs, warm | `/sql` | 12.00 / 100.35 | 5.83 / 8.00 |
| NULLs (~5 % in 6 or 50 columns), cold | dataset | 16.47 / 134.29 | 17.09 / 118.50 |
| NULLs, cold | `/sql` | 16.55 / 131.11 | 17.28 / 120.40 |
| NULLs, warm | dataset | 21.76 / 160.47 | 5.31 / 8.79 * |
| NULLs, warm | `/sql` | 16.73 / 132.26 | 5.71 / 9.35 * |

\* Deferred (P2-1): the follow-up's measuring time isn't in these figures.

**Does it matter?** No.
- The cold first page is never slower. On no-NULL sources the profile costs almost nothing: `count(col)` on a column with no NULLs is answered from DuckDB's column statistics.
- On the NULL-heavy source the cold first page is about the same (8 columns) or faster (52 columns). The profile's full scan replaces the inline measurement, because those pages are now deferred.
- Without deferral (targets ≤ 100k rows), the extra profile is bounded by about 100k rows' worth of `count`s, a few ms once per engine.
- The remaining tail is P3-2.

## 3. The four changed counter assertions

Each asserts 2 after the first request (source profile plus page stats) and 2 after the rest. That still catches page stats being recomputed. It **does not** catch the source profile rerunning, because every later request in those tests hits the page-stats cache first. The mutation check confirms it (P2-3).

## 4. Tests

- `sorted_page_reports_source_fractions_and_measures_only_nullable_columns` is real.
  - It reads the QueryLog and fails if any of `id`/`k`/`price` appear in a `… IS NULL THEN 1.0` query.
  - With the `stats.rs` hunk reverted it fails, re-run here.
  - It covers both the dataset route and `/sql`.
  - A broken skip (e.g. `!= Some(0.0)` inverted, or `source` built only for dedupe again) turns it red.
- The redefinition guard is vacuous (P2-2).
- `_request` should go (P3-1).
- The `is_ratio` change matches only the new step: `within 2x` appears nowhere else.
- The Python width guard now counts 9 cases, which is right.

## Gate (this repo, unmodified tree)

- `docs/loop/gate.sh quick features::pages::service::tests sorted_page_reports_source_fractions_and_measures_only_nullable_columns view_that_redefines_a_column_under_its_name_still_measures_it cached_dataset_sort_reuses_prewarmed_stats cached_sql_sort_reuses_prewarmed_stats deferred_fractions`: **GATE PASSED**. Fmt, clippy and architecture (11) passed; the 20 page-service unit tests and each named test passed.
- `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1`: **9 passed**, 131.6 s.

| Route | 8 cols (ms) | 52 cols (ms) | 2x limit (ms) |
|--|--:|--:|--:|
| Dataset | 4.99 | 7.13 | 9.98 |
| `/sql` | 5.44 | 7.78 | 10.88 |

## Housekeeping

Read-only on the repo. The scratch worktree (`/private/tmp/claude-501/s/578096683981/scratchpad/wt`) was removed and pruned. Its builds shared `target/`, and the only extra artifacts are the scratch-path quark-core test binaries. Disk is at 16 GiB free, above the 8 GiB floor. No perf or release builds were made, and no commits, agents or remote operations.
