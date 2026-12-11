# SPL-19 download recheck, round 1

Worker: `spl19-recheck1`. Verdict: **ship**.

All four prior findings are **fixed**. No new P0, P1 or P2 findings.

Reviewed the full uncommitted tracked diff and the untracked implementation/tests on `rust-desktop/macos-backlog`, based on `0cbdc3a03d8a9e91655c3884ac009f26df7ec50f`. Read the shared rules, original review, fix report, task briefs, L30/L31 and `CLAUDE.md`. CodeGraph reported no usable index; source inspection followed. No production or test file was edited; this report is the only authored repository change.

## Prior findings

| Finding | Status | Independent recheck |
| --- | --- | --- |
| SPL19-R1 — P1 — cleanup ownership | **fixed** | `self_test.rs:47` creates a per-run filename using `generate_token`; `secure.rs:36` fills 32 bytes from system randomness. `downloads.rs:79` recognizes the exact run name or its numeric collision suffix, consumes the available name once, and records URL, destination and ownership together. `downloads.rs:97` removes that URL's record once and deletes only its recorded destination on success. The five filesystem cleanup tests passed, including the two original unrelated names, wrong/unregistered Finished events, malicious supplied path, duplicate Finished, second Requested and failed completion. Additional interleaving and threaded probes passed (below). |
| SPL19-R2 — P2 — absolute-path disclosure | **fixed** | `downloads.rs:109` applies `Path::file_name()` after selecting supplied Finished path or Requested fallback, then emits `{url, filename, success}`. Full paths remain in Rust. The payload test passed for both branches with exact fields and collision suffixes, no `path` field and no parent directory. `frontend/src/lib/downloads.ts:5` and its fixtures now use `filename`; the six frontend download tests passed. |
| SPL19-R3 — P2 — Rust tests absent from regular CI | **fixed** | `.github/workflows/ci.yml:41` runs `cargo test -p quark --locked` in the ordinary three-OS `core` matrix, after the existing frontend build and Linux native-dependency setup. I ran that exact command: all 12 tests passed, including all six policy tests. An isolated in-memory `.sh`-allowing mutation failed the existing extension test. The bundled native smoke test remains restricted to main/manual workflows at `ci.yml:57`; that restriction does not apply to the new package-test step. |
| SPL19-R4 — P2 — Escape after JSON/workbook success | **fixed** | `ExportMenu.svelte:76` handles `saved` before the nested-pane branch. The original function-body reproduction now calls `onClose` once for root, JSON and sheets. I also ran the new browser test through `npm run test:live -- downloads`: CSV, Parquet, JSON and XLSX all dismissed on one Escape and returned focus to the Export trigger, with the automatic close timer paused. |

## Ownership and concurrency

The handler's `Mutex<Downloads>` covers recognition, claiming and insertion on Requested and removal/cleanup on Finished (`downloads.rs:31`, `:44`, `:54`). The temporary guard is released before `webview.eval` at line 58, so evaluating the callback does not retain the bookkeeping lock. An ordinary download cannot acquire cleanup ownership merely by supplying a similar prefix or an arbitrary Finished path. Ordinary app launches have no self-test name.

Beyond the checked-in tests, I compiled the current `Requested`, `Downloads` and `matches_self_test_name` definitions directly from source through `rustc --test -`, using existing dependency artifacts and a temporary executable. No repository source was mutated. Two additional tests passed:

- **90 valid event orderings** for three distinct URLs, preserving Requested-before-Finished for each: one collision-suffixed owned file, `quark-self-test-budget.csv`, and `quark-self-testimony.json`. Every Finished was deliberately supplied the unrelated budget path. At every step the unrelated files survived, the owned file disappeared only after its own successful Finished, and the final records were empty.
- **12 concurrent threads**, each registering a distinct URL and synchronizing before completion through the same `Arc<Mutex<Downloads>>`: exactly the owned file was removed, all 11 unrelated files survived, and all records were consumed.

These exercise the actual bookkeeping definitions, not native WebKit callbacks. The app helper and self-test each create a fresh object URL for their own download. The installed Wry 0.57.0 macOS source also confirms that it chooses a collision suffix before Requested and supplies `None` on Finished, matching the retained-destination fallback.

An independent frontend probe with two same-name exports completed them in reverse order. Each promise received its own filename/suffix, and the global stayed installed until the final waiter settled. A fake-timer probe resolved the fallback at 60 seconds to `Download started: late.csv`; a late callback neither settled nor revoked again, and the global was removed.

## Test wiring and mutation evidence

The browser test is **wired into regular CI**, not merely an uncalled script:

1. `frontend/package.json:13` maps `test:live` to `tests/live/harness.mjs`.
2. `harness.mjs:101` discovers all `*-browser.mjs` files when no filter is supplied; line 106 propagates a failing child exit.
3. `.github/workflows/ci.yml:164` invokes that unfiltered command in the ordinary `live` job, with Playwright WebKit. `downloads-browser.mjs` matches its discovery rule.
4. My filtered run printed `# downloads-browser.mjs` and all four successful format assertions. It freezes the close timer, moves focus off the trigger, presses Escape once, and checks both panel detachment and restored focus.

The local browser run used the already installed `/tmp/spl19-pw` Playwright 1.58.2 and Chromium with reduced motion. CI specifies Playwright 1.56.1 and WebKit; that exact environment was not run locally. This interaction coverage uses the browser download branch and real Rust API, not the Tauri Finished bridge.

For a read-only mutation recheck, the stdin Rust harness also used the current policy/origin function definitions and the six existing policy test bodies. Baseline, including the two ownership probes: **8 passed**. Changing only the in-memory predicate to additionally accept `.sh` produced:

```text
IN-MEMORY WIDENED EXTENSION MUTATION: exit 101
test policy_tests::download_refuses_other_extensions ... FAILED
"run.sh"
test result: FAILED. 5 passed; 1 failed; 2 filtered out
```

This is independent mutation evidence for the existing assertions, not a claim that I mutated the workspace and reran Cargo. The unchanged workspace's exact new CI command passed separately. Temporary probe artifacts were removed.

## Gates

All Rust commands used `export PATH="$HOME/.cargo/bin:$PATH"` first.

| Check | Result |
| --- | --- |
| `docs/loop/gate.sh quick download_` | **PASS**, exit 0: fmt, workspace clippy, 11 architecture tests, 12 download tests; `== GATE PASSED` |
| `cargo test -p quark --locked` | **PASS**, exit 0: 12 tests, no failures; binary/doc targets have zero tests |
| `cd frontend && npm test && npm run check` | **PASS**, exit 0: 156 tests; 0 Svelte errors and 0 warnings |
| `cd frontend && PLAYWRIGHT_MODULE=/tmp/spl19-pw/node_modules/playwright/index.mjs QUARK_LIVE_BROWSER=chromium npm run test:live -- downloads` | **PASS**, exit 0: CSV, Parquet, JSON and XLSX saved-state Escape/focus assertions |
| Svelte autofixer analysis of `ExportMenu.svelte` and `App.svelte` | **PASS** for issues: both `issues: []`; suggestions concern existing effects/maps/sets |
| Independent ownership, policy-mutation and frontend probes | **PASS**, with the intended mutation failure described above |
| `git diff --check` | **PASS** |

## Scope and limits

The result remains in the existing Export organism, reuses the Icon atom and panel styles, and retains `role="status"`; the global reduced-motion rule covers its transitions. No new component duplication or eval-injection construction was found. The native callback still serializes data through `serde_json` before direct evaluation.

No fresh GUI/native self-test, packaged-origin run, full suite, Windows/Linux native execution or remote CI execution was performed. The fix worker's local native exit-0 report remains that worker's evidence. The browser run does not establish native cleanup or save completion, and the Rust probes do not establish native interleaving behavior. Screen-reader announcement behavior was not tested. No commits, remotes, Linear, credentials or other agents were touched. The `hc` children ran only gates and analysis commands.

## Reviewed source fingerprints

```text
fb7ce7d66ebb68103eb6ba6d3a45773e89c7144c533cba6ea3e419198aac2cee  .github/workflows/ci.yml
40dcfd4fc81b398f5a72b288d5da94284f3bdc21db720f1211a4a3f14f816ee4  frontend/package.json
522bf31432adae53c3cc702b6632350d67f7d267581c14454f6b8b412909fa42  src-tauri/src/downloads.rs
1720b91aa062998d64ffe7a258139fc195b604b98f9119fbd3f6624a8f17dd0a  src-tauri/src/downloads/tests.rs
fa2285410239adcee57a9325632ab75b8b11571642775d884aff76d3efa2adba  src-tauri/src/self_test.rs
e17e74a37336b382958fb05eb929263a54f61c4d5e9d382e6958fb3540744145  src-tauri/src/lib.rs
22b9d94d05ae8b8822b7bf126963856f6914b66ffcbafafb6cfd9c9bf818ec41  frontend/src/lib/downloads.ts
f9685d17c33e52add67bcde3b62a74f2e8d7b9653b0351d2b2c945dc7ef524c9  frontend/tests/downloads.test.js
ffb012f1a0aefc6825e1c21582f2e71056906da2cfb396669bfe4d036dde0c91  frontend/tests/live/downloads-browser.mjs
8eef1f3ec68f24472cbc3d7df5087902f3d80d6c63afcd816a0e5c21e54928f7  frontend/src/components/organisms/ExportMenu.svelte
68cc21ce45849019af36c119ff9d744a1c507dd2fd54fc69ac25a3e26ee9074e  frontend/src/App.svelte
```
