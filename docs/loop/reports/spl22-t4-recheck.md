# SPL-22 T4 recheck: review fixes

Worker `spl22-t4-recheck`. Brief: `docs/loop/briefs/spl22-t4-recheck.md`. Inputs: `spl22-t4-review.md`, ledger L97, `spl22-t4-fix.md`. Read-only. Mutations and a scratch test were applied temporarily and then restored. Afterwards `git diff` matched the pre-recheck snapshot byte for byte, and the scratch test file was deleted before the gate ran.

**Verdict: `ship`.** P1-1, P2-1, P2-2, P2-4 and P2-5 are fixed. Each new guard fails when its fix is removed. No new P0 or P1. Two P2s and one note are below; none of them blocks the commit.

## Gate (run by this rechecker)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick` | GATE PASSED (fmt, clippy `-D warnings` on all targets, 11/11 architecture checks) |
| `cargo test -p quark-core --locked --test deferred_fractions` | 9/9 |
| `cargo test -p quark-core --locked --lib kept_probe` | 1/1 |
| `npm --prefix frontend test` | 174/174 |
| `npm --prefix frontend run check` | 0 errors, 0 warnings |
| `npm --prefix frontend run test:null-fractions-browser` (`PLAYWRIGHT_EXECUTABLE_PATH` = cached Chromium 1217) | 4/4 |
| `QUARK_PERF_WIDTH=ratio cargo test … the_same_at_8_and_52_columns -- --test-threads 1` | 8/8, 138 s. NULL fixture `grp` first page 101.6 ms ≤ 114.8; `sku` 100.9 ≤ 123.2; `/sql grp` 82.3 ≤ 108.7; deduped first page 85.7 ≤ 109.6 |

## Fix verification by mutation

Each fix was removed in turn, the named guard was run, and the file was restored. All restores were checked with `cmp`.

| Fix | Mutation (fix removed) | Guard | Result |
|--|--|--|--|
| P1-1 | The effect's key, body and merge key come from the live controls (`prefetchContext()`) again, as before the fix | browser test 1 (restore a join Version while its preview waits) | **fails** (only test 1) |
| P2-1 | The effect reads `result` again (`void result;` before the `untrack`) | browser test 2 (page promotion) | **fails** (only test 2) |
| P2-2 | Probe keeps `min(pos, 99)` instead of 101 | `kept_probe_bounds_rowids_but_counts_the_whole_relation`, `deduped_page_of_at_most_100_kept_rows_stays_inline`, and my oracle test (below) | **all fail** |
| P2-4 | The menu goes back to `{#if pending}<NullGauge/>{:else}<small>%</small>{/if}` | browser test 3 (menu keeps its gauge) | **fails** (only test 3) |
| P2-5 | `getDatasetNullFractions` re-exported from `api.ts` | browser test 4 (only the SQL fraction API is exported) | **fails** (only test 4) |

The merge-time key comparison in the effect (`mergeNullFractions(…, askedKey, nullFractionsKey(resultRequest))`) can't be mutated to a failure. Any change of key reruns the effect first, and the cleanup aborts the controller, so the `.then` returns before it merges. The comparison is a redundant second guard, not a defect. P2-3 belongs to the orchestrator's gate list, and the whole-file `deferred_fractions` run above covers it.

## P1-1 again: every path that writes `result` or `resultRequest`

I grepped every assignment in `App.svelte`: no `bind:result`, no field writes, no other setters.

| Path | `result` | `resultRequest` | Consistent? |
|--|--|--|--|
| `runSql` (2390-2397). Opening a dataset, version restore, join replay and every control change go through it. | `next` | `{targetNodeId, ...body}`, the same snapshot that was sent | Yes. `loadingData = true` before the await blanks the key and aborts the old follow-up. A superseded run (`id !== requestId`) and a failure change neither, and the old follow-up re-arms against the unchanged pair. |
| Undo/redo (1699-1715) | `next` | same `targetNodeId` and `body` as the fetch | Yes. A stale-history return changes neither. If undo and a `runSql` race, each write still sets a matching pair. |
| Column mutation (1279-1291) | `next` | same body (`dedupe_columns: []`) | Yes |
| Cell edit (3010-3021) | `next` | same body | Yes. With `dedupe_columns: []` the page is never pending, so no follow-up can be in flight against it. |
| Workspace reset (2064) | `null` | `null` | Yes |
| `promotePage` (2707) | rows and page only; `columns` kept | unchanged | Yes for fractions. The columns and request still describe the same query. But see P2-2 below for the rows. |
| Follow-up merge (2732) | columns only | unchanged | Yes |

I also checked these cases:
- An aborted follow-up is silent. A failed one shows an error only if its key still matches.
- When a merge lands and resolves every pending column, the key goes to `''`, and the cleanup aborts a controller that has already finished, which is harmless.
- If the follow-up leaves some columns pending (no such name), the key doesn't change, so it can't loop.
- During the `await` of the version restore or `openDataset` (the review's scenario), the request tag doesn't change, so no second follow-up goes out. The browser test proves this, and the mutation above shows that it fails without the fix.

## P2-2's new probe: exactness and memory

I ran a temporary oracle integration test (now deleted; copy in my scratchpad). The fixture is a 200,003-row cached View. `g99`, `g100` and `g101` keep exactly 99, 100 and 101 rows. `s = i % 3` is a sort column full of ties. `v` and `t` have NULLs that vary *within* each group, so the fraction depends on which row is kept. With `page_size: 1000`, one page holds every kept row, and the oracle is the NULL share in the rows that page actually returns.

The test covered four targets:
- the dataset;
- `/sql SELECT * FROM main.t`;
- a `/sql` formula View in the UI's `mutation_source` shape, with `nullif("id" % 3, 0)` and `v` replaced by `"v" + 0`;
- a `/sql` formula View with `"id" * 2`.

Each target ran with no sort, with `s asc` and with `s desc` (ties), with a filter (`id > 150000`), with a two-key dedupe (300 kept), and with an empty kept set.

- **99 and 100 kept rows:** stay inline and match the oracle exactly for every column, ties, filters and formulas included. The mutation run shows this path really goes through the bounded rowids.
- **101 and 300 kept rows:** pending. Already-inline `0.0` columns match the oracle, and the follow-up matches it exactly.
- **Empty kept set:** `total_rows` 0, all fractions `0.0`. `unnest([]::BIGINT[])` works.
- **Ties:** the dedupe ordering always ends in `position ASC`, so `kept` is deterministic, and the probe's rowids are exactly the rows the page shows.
- **Non-cached formula SQL** (a bare `CASE`/`coalesce` without the `mutation_source` wrapper) gets no rowid table, so it stays on the old inline `compute_stats` path, which is exact.
- **Memory:** `min(pos, 101)` is a bounded top-n aggregate, and `array_to_string` sees at most 101 integers. No `list()` and no window over the kept set.

## New problems in the uncommitted diff (outside `docs/loop`)

### P2-1. The browser guards for P1-1, P2-1, P2-4 and P2-5 run in no gate and no CI

`frontend/tests/null-fractions-browser.mjs` runs only through `npm run test:null-fractions-browser`. That script is not part of `npm test`, `gate.sh quick` or `gate.sh full` (`gate.sh:19` runs `npm test`, and the live job installs only WebKit), nor of `.github`. On this machine it also needs `PLAYWRIGHT_EXECUTABLE_PATH` pointing at a Chromium. This matches the repo's other `*-browser` scripts, but it means the only regression test for the P1 is never run automatically.

**Failure scenario:** a later edit builds the follow-up body from `prefetchContext()` again (my F1 mutation). `gate.sh full` and CI stay green, and the wrong-fraction bug comes back unnoticed.

**Fix:** add the script to `gate.sh full` (with a Chromium install, or WebKit if the test passes there). The P2-5 assertion could also move into `tests/null-fractions.test.js` so that `npm test` covers it. Record the decision in the ledger.

### P2-2 (pre-existing, not T4). Background page prefetch still uses the live controls, so it can promote rows of a different query

`fetchPageBackground` and `fetchSnapshot` (2741-2760) build their request from `prefetchContext()`: the live `sqlBase`, `filters`, `sorts` and `dedupeColumns`. They validate it against `currentQueryKey()`, which also comes from the live controls. This is the same window as the review's P1-1. During the `await api.previewJoinWorkspace` in a version restore or `openDataset`, the controls are already the new ones, `result` is still the old page, and `loadingData` is false.

**Failure scenario:** the user scrolls the old page during that await. The background fetch returns page *N* of the new query, and `promotePage` puts those rows under the old page's headers. If the replay then fails, the rows stay. Fractions are unaffected, because `promotePage` keeps `columns` and the request tag.

T4 didn't introduce this; it was there before. It is out of T4's scope, so it belongs in a separate issue: key the prefetch on `resultRequest`, the way T4's follow-up now is.

### Note (no change asked)

No test pins the P2-2 *performance* property, that pages with 100 or fewer kept rows no longer repeat the dedupe. The width-ratio gate would still pass if `stats::load` fell back to `compute_stats` over `relation`, because before T4 it passed at about the same margins. Correctness is pinned. The speed-up is recorded only in the fix report's timings.

## Handoff

Ship T4. Rule on P2-1 (whether the browser guard belongs in the gate) and file P2-2 as its own issue. My scratch files (`backup/`, the mutation runner and the oracle test copy) are in my session scratchpad and are deleted after this report.
