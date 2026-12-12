# SPL-22 T4b review fixes

Worker: `spl22-t4b-fix`. Binding scope: brief and ledger L99.
Status: **PASS** for both requested fixes and all required local gates.

## Changes

- `frontend/package.json`: the existing npm script explicitly requests TAP, prints it through awk, and succeeds only when TAP contains `# pass` greater than zero, `# skipped 0`, and `# todo 0`. Bash `pipefail` preserves a failing Node exit even when all three summary conditions hold. The check lives once in the npm script; the existing gate and live CI step both already call it.
- `tests/test_ci_supply_chain.py`: asserts that the live job has a step running `test:null-fractions-browser` with `QUARK_LIVE_BROWSER: webkit`. Two parametrized negative controls remove that step or its browser env entry from an in-memory copy of the actual parsed workflow; each must raise the new assertion.

No changes to the App, browser regressions, workflow, gate, ledger, or other workers' files.

## Required gates

| Command | Result |
| --- | --- |
| `QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser` | Exit 0; tests 6, pass 6, fail 0, skipped 0, todo 0 |
| `uv run pytest tests/test_ci_supply_chain.py -q` | Exit 0; 61 passed, including both removal controls |
| `docs/loop/gate.sh quick` | Exit 0; fmt, clippy and 11 architecture tests passed; GATE PASSED |
| `git diff --check` | Exit 0 |

Rustup was first on PATH and `CARGO_INCREMENTAL=0` for pytest (which invokes cargo tree) and the quick gate. No release build was run.

## P1 negative controls through the actual npm script

Scratch files were created in the session scratchpad
`/tmp/spl22-t4b-fix-01a268de/`, outside the repository. Each imported
`test` from `node:test` and contained one of:

- `test.skip('scratch skip', () => {});`
- `test.todo('scratch todo');`
- `test('scratch failure', () => { throw new Error('deliberate failure'); });`

Each was appended to the real suite with:
`QUARK_LIVE_BROWSER=webkit PLAYWRIGHT_EXECUTABLE_PATH= npm --prefix frontend run test:null-fractions-browser -- <absolute-scratch-file>`.

| Scratch case | Tests | Pass | Fail | Skipped | Todo | npm exit |
| --- | --- | --- | --- | --- | --- | --- |
| skip | 7 | 6 | 0 | 1 | 0 | 1 |
| todo | 7 | 6 | 0 | 0 | 1 | 1 |
| deliberate failure | 7 | 6 | 1 | 0 | 0 | 1 |

The skip and todo cases prove rejection even while the real suite passes.
The failure case satisfies all three positive TAP conditions and still exits 1,
proving upstream failures are preserved. All scratch tests and the probe runner
were deleted afterwards.

Limits: no hosted CI or full gate was run; this is local WebKit and quick-gate evidence. The npm guard uses Bash and awk, available in its current Linux CI and macOS gate callers.
