# SPL-22 T4b second recheck

Worker `spl22-t4b-recheck2`. Inputs: `docs/loop/reports/spl22-t4b-recheck.md`, ledger L100, `docs/loop/reports/spl22-t4b-fix2.md`, and the uncommitted diff outside `docs/loop`.

**Verdict: `ship`.** P1-2 is fixed. Every case in the brief fails, the real file passes on WebKit, and the gates pass. There are no new P0 or P1 findings.

## Probes (node v22.23.1; scratch files in my session scratchpad, now deleted)

Method B: the exact `package.json` script text, with `tests/null-fractions-browser.mjs` replaced by the scratch path, run through `sh -c` from `frontend/`. Method A: the real npm script, with the scratch file appended after `--`.

| Case | Method | TAP top-level / summary | Exit | OK? |
|--|--|--|--|--|
| zero tests (empty file) | B | `ok 1 - …/empty.mjs`; pass 1 | 1 | yes |
| zero tests (tests behind `if (process.env.NOPE)`) | B | `ok 1 - …/guarded.mjs`; pass 1 | 1 | yes |
| real file + empty file | A (WebKit) | `ok 1 - …/empty.mjs`, then the 6 real tests; pass 7 | 1 | yes |
| `test.skip` | B | pass 0, skipped 1 | 1 | yes |
| `test.todo` | B | pass 0, todo 1 | 1 | yes |
| failing test | B | pass 0, fail 1 | 1 | yes |
| crash (throw at module load) | B | `not ok 1 - …/crash.mjs`; fail 1 | 1 | yes |
| passing test, then `process.exit(3)` in a later test | B | pass 1, fail 1, skipped 0, todo 0. Every awk condition holds, so pipefail is what fails it | 1 | yes |
| passing test, then `process.exit(3)` in `after` | B | file `not ok`; fail 1 | 1 | yes |
| control: one passing test | B | `ok 1 - p`; pass 1 | 0 | yes |
| **real file, WebKit** | A | tests 6, pass 6, fail 0, skipped 0, todo 0 | **0** | yes |

## Can the new clause match a real passing run?

The clause is `/^ok [0-9]+ - .*\.mjs$/`. It matches only a top-level (unindented) passing result whose description ends in `.mjs`. In node's TAP output, that is the file wrapper node emits when a file registers no tests.

- **Real test names.** In a real run, the top-level results are the test names. None of the 6 ends in `.mjs` (checked in the real output above).
- **Nested results.** Subtest results are indented, so `^ok` doesn't match them.
- **SKIP and TODO.** Those lines end in `# SKIP` or `# TODO`.
- **Stray stdout.** Output a test prints to stdout is reported as `#` diagnostics, never at the start of a line.
- **Shell quoting.** `\\.mjs` in the JSON becomes `\.mjs` in awk: inside bash double quotes, `\.` is passed through unchanged. The empty-file probe shows the clause fires.

Only one thing could still trip it: a future test whose title ends in `.mjs`. That would fail loudly, not pass silently, so it's safe (note N3, no action).

## Diff outside `docs/loop`

The diff is 5 files, 111 insertions and 14 deletions. Since the first recheck, the only change is fix2's awk clause in `frontend/package.json`, which adds `empty` and `!empty`. Nothing else is new. The earlier notes N1 (needs bash/awk) and N2 (step order not asserted) still stand, and neither needs action.

## Gate (run by this recheck)

| Check | Result |
|--|--|
| `QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser` | exit 0; 6/6 pass |
| `uv run pytest tests/test_ci_supply_chain.py -q` | 61 passed |
| `docs/loop/gate.sh quick` | GATE PASSED |
