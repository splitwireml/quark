# SPL-22 T4b tests: background prefetch keyed on the displayed page

Worker `spl22-t4b-tests`. Brief: `docs/loop/briefs/spl22-t4b-tests.md`. Inputs: `spl22-t4-recheck.md` (P2-1, P2-2) and ledger L98. No production file changed. `git diff src/` is empty.

## 1. New regression tests (red today)

File: `frontend/tests/null-fractions-browser.mjs` (extended).

The mock's changes:
- `/sql` rows of an undeduped query now start at `NEW_QUERY_ROW` (1,000,000). The displayed v2 page is deduped on `id`, and the query being restored (v1, a join) is not. A row from the new query is therefore recognisable under the old page. The old four tests never show undeduped rows, so nothing changes for them.
- `openGrid({ extraView: true })` adds a second View, "Joined View". Its only Version replays a join, so `openDataset` awaits `previewJoinWorkspace`.
- The browser engine is chosen by `QUARK_LIVE_BROWSER` (`chromium` or `webkit`), as in `tests/live/harness.mjs`. The default stays `chromium`, so `npm run test:null-fractions-browser` behaves as before.

The new tests both use the shared helper `scrollAndDragOldPage`. It runs while `previewJoinWorkspace` is held: it scrolls the grid twice, which fires `fetchPageBackground`, then holds the row-scrollbar thumb at 70 %, which fires `fetchSnapshot`, then releases.

| Test | Holds the join during | Asserts |
|--|--|--|
| `scrolling while a join Version restore waits keeps the old page on its own query` | restoring v1 from v2 | 1. Background and snapshot requests both fired (so the test can't pass vacuously). 2. Every `/sql` request sent during the hold has the displayed request's `sql`, `filters`, `sorts` and `dedupe_columns`. 3. Neither the held snapshot nor the released grid shows a row ≥ `NEW_QUERY_ROW`. |
| `scrolling while openDataset waits for a join preview keeps the old page on its own query` | opening "Joined View" from the rail | same |

**Today (HEAD + this test file):** 4 pass, 2 fail on both engines. Both failures read `page 2 (size 100) was fetched for the query being restored, not the displayed one`, with `dedupe_columns: []` sent where `['id']` was expected. Before the assertions were tightened, a debug run showed 6 background requests and 2 snapshots during the hold, and visible ids up to 1,000,723. The new query's rows really reach the old page, through both the scroll path and the held-thumb snapshot path.

**A candidate fix makes them pass.** I applied it temporarily and restored it afterwards, checking with `cmp`. In `prefetchContext`, the fix builds the request from `resultRequest`, and the guards compare against a key from `resultRequest` (without `page`/`page_size`) instead of `currentQueryKey()`. With it, 6/6 pass on Chromium and on WebKit. The tests don't demand a specific design: a fix that skips the prefetch during the await would still fail the "background and snapshot fired" assertions. That is deliberate, because L98 asks for prefetch keyed on `resultRequest`, not suppressed.

## 2. `null-fractions-browser.mjs` on WebKit

**It passes.** With `QUARK_LIVE_BROWSER=webkit` (Playwright 1.56.1, cached `webkit-2215`), the four pre-existing tests pass in 3 out of 3 runs. That covers restore fractions, page promotion, the menu gauge with and without reduced motion, and the API export. With the candidate fix the two new tests pass on WebKit too. Nothing needs Chromium, so per L98 the file can run on WebKit in `gate.sh full` and in CI's live job. Gate and CI wiring are untouched, as the brief asks.

Caveat: don't set `PLAYWRIGHT_EXECUTABLE_PATH` with `QUARK_LIVE_BROWSER=webkit`. The launch passes that path to whichever engine is chosen, and a Chromium path makes every WebKit test fail. The wiring task should either leave it unset for WebKit or apply it only to Chromium.

## Gate list

```
# red today, green after T4b (both engines)
QUARK_LIVE_BROWSER=webkit node --test frontend/tests/null-fractions-browser.mjs
PLAYWRIGHT_EXECUTABLE_PATH="$HOME/Library/Caches/ms-playwright/chromium-1217/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" npm --prefix frontend run test:null-fractions-browser
# targeted
QUARK_LIVE_BROWSER=webkit node --test --test-name-pattern="scrolling while" frontend/tests/null-fractions-browser.mjs
# unchanged suites
npm --prefix frontend test
docs/loop/gate.sh quick
```

The two new test names:
- `scrolling while a join Version restore waits keeps the old page on its own query`
- `scrolling while openDataset waits for a join preview keeps the old page on its own query`

Scratch: the App.svelte backup was used only for the mutation and has been deleted.
