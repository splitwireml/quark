# SPL-22 T4b recheck

Worker `spl22-t4b-recheck`. Inputs: `docs/loop/reports/spl22-t4b-review.md`, ledger L99, `docs/loop/reports/spl22-t4b-fix.md`, and the uncommitted diff outside `docs/loop`.

**Verdict: `fix`.** P2-1 is fixed. P1-1 is mostly fixed, but the brief's "zero tests" case still passes: a test file that registers no tests exits 0.

## Gate (run by this recheck)

| Check | Result |
|--|--|
| `QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser` | exit 0; tests 6, pass 6, fail 0, skipped 0, todo 0 |
| `uv run pytest tests/test_ci_supply_chain.py -q` | 61 passed |
| `docs/loop/gate.sh quick` | GATE PASSED |

## P1-1: probes of the npm script (scratch files in my session scratchpad only)

Method A: the real npm script, with a scratch file appended (`npm … run test:null-fractions-browser -- <scratch>`, WebKit).
Method B: the exact script text from `package.json`, with `tests/null-fractions-browser.mjs` replaced by the scratch file, run through `sh -c`. This isolates the case where the real file has no tests at all.

| Case | Method | TAP summary | Exit | Expected | OK? |
|--|--|--|--|--|--|
| real file | A | 6 pass, 0 skip, 0 todo | 0 | 0 | yes |
| real + `test.skip` | A | 6 pass, 1 skip | 1 | ≠0 | yes |
| `test.skip` only | B | 0 pass, 1 skip | 1 | ≠0 | yes |
| `test.todo` only | B | 0 pass, 1 todo | 1 | ≠0 | yes |
| nested `t.test(…, {skip:true})` | B | 2 pass, 1 skip | 1 | ≠0 | yes |
| failing test | B | 0 pass, 1 fail | 1 | ≠0 | yes |
| runner crash (throw at module load) | B | 1 fail | 1 | ≠0 | yes |
| passing test, then `process.exit(3)` (awk conditions all true; only pipefail can catch it) | B | 1 pass, 1 fail, 0 skip, 0 todo | 1 | ≠0 | yes, pipefail holds |
| **file with zero tests** | B | **`ok 1 - …/empty.mjs`, `# pass 1`** | **0** | ≠0 | **no** |
| real + `--test-name-pattern=nomatch` | A | all 6 ran; node ignores the flag after the file | 0 | n/a | n/a, no vacuous path |

### P1-2 (new). Zero tests still pass

When a file under `node --test` registers no tests, node reports the file itself as one passing test (`ok 1 - /path/file.mjs`, `# tests 1`, `# pass 1`). So the `# pass > 0` check that L99 relies on is vacuous in exactly the case it is meant to catch. The same thing happens with a name pattern that matches nothing (seen with `node --test --test-name-pattern=nomatch`, where the inner plan is `1..0`), although the npm script's argument order means that can't reach node today.

**Failure scenario:** a later edit puts the tests behind a guard (`if (process.env.QUARK_LIVE_BROWSER) test(…)`), or moves them into a helper that never gets called. The file loads cleanly with zero tests, and both CI and `gate.sh full` stay green while the L98 regression is no longer guarded. The brief requires that zero tests fail the step.

**Fix (one awk clause, same place):** fail when a top-level TAP result names a file, which is node's wrapper for a file with no tests: add `/^ok [0-9]+ - .*\.mjs$/ { empty=1 }` and change the exit to `!(passed && skipped && todo && !empty)`. I checked the regex against the saved outputs: it matches the empty-file run (1 line) and neither the real run nor a one-test file (0). Pinning `# pass 6` would also work, but every new test would then need the count edited.

## P2-1: supply-chain assertion

`test_live_job_runs_null_fractions_on_webkit` plus the two parametrized negative controls pass (3/3). I checked independently against deep copies of the parsed `ci.yml`. The predicate is true for the real file and false for each of these mutations: step dropped, `env` dropped, `QUARK_LIVE_BROWSER: chromium`, step moved to another job. **Fixed.**

## New problems in the diff (outside `docs/loop`)

None at P0 to P2. Notes:

- N1: the npm script now needs `bash` and `awk`. Both callers (Linux CI, macOS gate) have them. A Windows `npm run` would break, but no Windows caller exists.
- N2: the supply-chain assertion doesn't check that the step comes after `Install Playwright WebKit`. If it were moved before, the run would fail loudly, not silently, so no action is needed.
- `App.svelte` and the browser tests are unchanged since the review. Its correctness analysis still holds.

I deleted my scratch files from the session scratchpad.
