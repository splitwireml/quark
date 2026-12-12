# SPL-22 T4b fix2

Worker: `spl22-t4b-fix2`. Result: **PASS** for the scoped fix and requested checks.

Read `_rules.md`, recheck P1-2 and binding ledger L100. Added the recheck's `/^ok [0-9]+ - .*\.mjs$/ { empty=1 }` clause to the existing TAP awk checks in `frontend/package.json`, and required `!empty` in its exit predicate. Existing pass, skipped, todo and pipefail checks remain intact. This worker changed only that script and this report; pre-existing worktree changes were preserved.

## Scratch proofs

Executed the exact updated npm script text through `sh -c`, replacing only `tests/null-fractions-browser.mjs` with each scratch file's absolute path, with `frontend` as cwd. Scratch files were under `$TMPDIR/codex-scratch/$CODEX_SESSION_ID/`, outside the repository, and were deleted after the probes.

| File | TAP summary | Exit | Result |
|--|--|--|--|
| Empty `.mjs` (zero registered tests) | Node's file wrapper: `ok 1 - <path>/zero.mjs`; pass 1, skipped 0, todo 0 | 1 | PASS: rejected |
| `test.skip` | pass 0, skipped 1, todo 0 | 1 | PASS: rejected |
| `test.todo` | pass 0, skipped 0, todo 1 | 1 | PASS: rejected |
| Throwing test | pass 0, fail 1 | 1 | PASS: rejected |
| Real file, npm script on WebKit | tests 6, pass 6, fail 0, skipped 0, todo 0 | 0 | PASS |

The zero-test probe establishes that the new clause rejects Node's vacuous passing file wrapper despite its positive pass count.

## Gates

- `QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser`: exit 0; six passed.
- `uv run pytest tests/test_ci_supply_chain.py -q`: exit 0; 61 passed in 0.32s.

No full gate, Rust build, commit, push or Linear operation was run. Scope is the requested TAP guard; independent recheck remains with the parent.
