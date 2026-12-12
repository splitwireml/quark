# SPL-22 T4b code: prefetch follows the displayed request

Worker `spl22-t4b-code`. Brief: `docs/loop/briefs/spl22-t4b-code.md`; rules: `_rules.md`; binding decision: ledger L98.

**Result: PASS for the requested worker gates.** Ready for independent review.

## Changes

- `frontend/src/App.svelte`: `prefetchContext()` now captures `resultRequest`, rather than the live SQL and controls. Both `fetchPageBackground` and `fetchSnapshot` validate responses against `nullFractionsKey(resultRequest)`, the same query identity used by T4's fraction follow-up. The existing generation and abort guards remain. Background failures are also recorded only for the displayed request. Page and page size are excluded from this query key; each request still uses the appropriate displayed-page or snapshot-window size.
- `docs/loop/gate.sh`: the full gate runs `test:null-fractions-browser` after installing WebKit, with `QUARK_LIVE_BROWSER=webkit`. It clears `PLAYWRIGHT_EXECUTABLE_PATH` for this command so an inherited Chromium override cannot launch Chromium as WebKit.
- `.github/workflows/ci.yml`: the live job runs the same browser suite on WebKit after the existing browser installation. All action SHA pins and existing `run:` strings are unchanged, so no existing pinned-string test needed an update.

No tester-owned tests, worker log, ledger, or brief was edited. No dependencies or Rust code changed. No commit or push.

## Verification

Before the fix, ran:

```sh
QUARK_LIVE_BROWSER=webkit node --test --test-name-pattern="scrolling while" frontend/tests/null-fractions-browser.mjs
```

Both tests failed: page 2 (size 100) sent `dedupe_columns: []` instead of the displayed request's `['id']`, during Version restore and during `openDataset` respectively.

After the fix:

| Check | Result |
|---|---|
| `docs/loop/gate.sh quick` | PASS: fmt, clippy with `-D warnings`, 11/11 architecture tests |
| `QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser` | PASS: 6/6, including both formerly failing regressions |
| `npm --prefix frontend test` | PASS: 174/174 |
| `npm --prefix frontend run check` | PASS: 0 errors, 0 warnings |
| `uv run pytest tests/test_ci_supply_chain.py -q` | PASS: 58/58 |
| `bash -n docs/loop/gate.sh` | PASS |
| `git diff --check` | PASS |
| Svelte autofixer on `App.svelte` | `issues: []`; suggestions concern existing effects and mutable collections outside this change |

Rust-related checks ran with rustup first on PATH and `CARGO_INCREMENTAL=0`, per the disk rule.

## Limits

The full gate and hosted CI were not run; the brief requests quick plus the listed focused suites. Browser evidence uses the real App with mocked API responses on local WebKit, not a live backend or user data. Independent review remains outstanding.
