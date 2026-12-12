# SPL-22 T4b review: prefetch keyed on the page's own request

Worker `spl22-t4b-review`. Brief: `docs/loop/briefs/spl22-t4b-review.md`. Scope: the uncommitted diff outside `docs/loop`, plus the `gate.sh` change: `App.svelte`, `null-fractions-browser.mjs`, `ci.yml` and `gate.sh`.

**Verdict: `fix`.** The App fix is correct, and the tests catch both prefetch paths. One P1: the brief requires that the gate and CI step cannot pass vacuously, and a skipped test still passes it. One P2 and two notes follow.

## Gate (run by this reviewer)

| Check | Result |
|--|--|
| `docs/loop/gate.sh quick` | GATE PASSED |
| `QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser` | 6/6, 0 skipped |
| `npm --prefix frontend test` | 174/174 |
| `uv run pytest tests/test_ci_supply_chain.py -q` | 58/58 |

## Mutations (WebKit, `--test-name-pattern="scrolling while"`, App.svelte restored and checked with `cmp`)

| Mutation | Result |
|--|--|
| M1: `App.svelte` at HEAD (live controls, `currentQueryKey()` guards) | **both fail**: `page 2 (size 100) was fetched for the query being restored` |
| M2: only `fetchSnapshot` sends live `dedupeColumns` | **both fail**: `page 21 (size 34)…`, so the snapshot path is guarded on its own |
| M3: only `fetchPageBackground` sends live `dedupeColumns` | **both fail**: `page 2 (size 100)…` |
| M4: drop the `resultRequest` key check from the snapshot guard | both pass (see N1) |

## Correctness: where `result` and `resultRequest` could disagree

All six `resultRequest` writes are paired with a `result` write in the same synchronous block: `applyColumnQuery` (1291), `restoreUndoPoint` (1715), `clearWorkspaceState` (2065, both null), `runSql` (2397), the cell edit (3019). `promotePage` changes only `result.rows`/`page`, and `nullFractionsKey` excludes `page`/`page_size`, so prefetch keeps working after a page promotion.

- **During a restore or `openDataset` await:** the controls change, so the `renderedQueryKey` effect calls `resetBackground()` and the `handleViewport` guard reopens. New requests are then built from `resultRequest`, which is the displayed query. That's the fix, and M1–M3 show it's needed.
- **Normal scrolling:** the new tests assert `background.length > 0` and `snapshots.length > 0`, and the four older tests (page promotion) still pass. The prefetch has not been suppressed.
- **After a filter:** `applyFilterChange` → `loadData` → `runSql` bumps `requestId`, calls `resetBackground`, and writes both fields together. Prefetch resumes on the new request.
- **After an undo:** `restoreUndoPoint` doesn't bump `requestId`, but it calls `resetBackground()` before writing `result` and `resultRequest`. That aborts every in-flight page and snapshot, so the `signal.aborted` guard drops them. Prefetches started afterwards read the new `resultRequest`.
- **A failed restore** that leaves new controls over the old page: prefetch still follows `resultRequest`, so it now shows the right rows. Before, it showed the wrong ones.

No path found where a background page or snapshot from another query lands under the current page.

## Findings

### P1-1. The gate and CI step passes when a test is skipped

`gate.sh full` and the live job run `node --test tests/null-fractions-browser.mjs` and trust its exit code. `node --test` exits 0 when tests are skipped or marked todo. I checked this with a scratch file holding only `test.skip`: `# skipped 1`, `exit=0`. The brief requires that "an empty match, or a skipped test, must fail it". There's no name pattern, so an empty match can't happen. A skip can, and nothing catches it.

**Failure scenario:** a later edit marks the WebKit-flaky regression `{ skip: process.env.CI }`, or adds a `test.skip` while debugging. CI and `gate.sh full` stay green, and the only guard for L98 stops running.

**Fix:** pass the step only if TAP shows `# skipped 0`, `# todo 0` and `# pass` > 0. Put it in one place both callers use. One option is the npm script, e.g. `node --test … | tee /dev/stderr | grep -q '^# skipped 0$'`, with `set -o pipefail` or an equivalent check that keeps a failing exit code. Another is a small wrapper that `gate.sh` and `ci.yml` both call.

### P2-1. No supply-chain test pins the new live-job step

`tests/test_ci_supply_chain.py` still passes after the change, but nothing asserts that the live job runs `test:null-fractions-browser` with `QUARK_LIVE_BROWSER: webkit`. There's a precedent: `test_width_ratios_run_only_on_macos_core` pins a step the same way.

**Failure scenario:** a later YAML cleanup drops the step, or the env line, and the file silently falls back to Chromium, which the live job never installs. With the env line gone, the step fails loudly. With the step gone, CI stays green and P2-1 from the T4 recheck comes back.

**Fix:** add one assertion that the `live` job has a step whose `run` contains `test:null-fractions-browser` and whose `env.QUARK_LIVE_BROWSER == 'webkit'`.

### N1 (note, no action). The key checks after the await are redundant

M4 survives. Each request is now built from `resultRequest`, and every change to `resultRequest` either bumps `requestId` or calls `resetBackground()` first, which aborts the request. So `context.key !== nullFractionsKey(resultRequest)` can't fire on its own. It's a cheap second guard, the same as T4's merge-time key that the recheck noted. Keeping it is fine.

### N2 (note, pre-existing, out of scope). Undo doesn't bump `requestId`

If a `runSql` is in flight when `restoreUndoPoint` lands, the later `runSql` response still matches `requestId` and replaces the undo's page. Both fields are written together, so it doesn't break T4b's invariant. It predates this task. I'm recording it for the orchestrator only.

## CI and gate wiring

- `ci.yml`: the new step runs after `Install Playwright WebKit`, with `QUARK_LIVE_BROWSER: webkit` set and no `PLAYWRIGHT_EXECUTABLE_PATH`. It adds no `uses:`, and all SHA pins are unchanged (58/58).
- `gate.sh full`: it runs after `npx playwright install webkit`, with `PLAYWRIGHT_EXECUTABLE_PATH=` cleared. An empty string is falsy, so no Chromium path leaks into WebKit. `set -e` aborts on failure.
- An unknown engine fails loudly. With `QUARK_LIVE_BROWSER=webkitt`, 0 pass and 6 fail.
- I didn't run `gate.sh full` or hosted CI.

Scratch (App.svelte backup and the skip probe) was in my session scratchpad and has been removed.
