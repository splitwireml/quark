# SPL-24 T8 diagnosis: why the 4,097-column refusal cost as much as a confirm on CI

Worker: spl24-t8-diagnose. Nothing staged or committed.

## Cause

The refusal does no work before the width cap. It waits on a lock.

`import_workbook` (`runtime/cache/workbook_import.rs`) takes `static IMPORTING: Mutex<()>` before it builds. Every workbook import in the process takes this lock, one at a time. libtest runs the two tests in `wide_sheet_confirm.rs` in parallel, in one process, so three imports compete for the lock:

- `sparse_sheet_of_4096_columns_confirms`: one 4,096-column confirm;
- the refusal test: a 4,096-column baseline, then the 4,097-column refusal.

When the refusal test's baseline takes the lock first, the other test's 4,096 import runs next. The refusal then waits that whole import out, so it times another test's import, not its own work. Whether the test fails depends on which import wins the lock first.

This explains every data point:

- **Windows (run 48986443652).** The binary ran for 21.03 s, about two ~10 s imports back to back. The refusal took 10.8 s against a 9.6 s baseline: 9.6 s baseline, then 10.8 s queued behind the other test, then about 0.006 s of its own. The other test finished last, at 21.03 s.
- **macOS and Ubuntu (run 48979910953).** These failed the old fixed 3 s bound at 4.7 s and 5.1 s: the same wait behind one debug-build import.
- **L116.** "Alone 0.02 s; beside the 4,096 confirm 1.54 s" was the same lock, misread as general contention.

## Evidence

The diagnosis used tagged `[DEBUG-t8]` timings: lock wait, `import_connection`, `stage_sheet` and `measure` in `import_workbook` and `build`, plus the confirm time in the test. It ran on a debug build, the same profile as CI. All the instrumentation is removed (`grep -rn DEBUG-t8 crates/` finds nothing).

Parallel run, representative (5 of 5 instrumented runs went red):

```
ThreadId(29) lock wait 333ns            <- one 4,096 import starts
  stage_sheet 97ms, measure 1.27s, build 1.59s ok=true
ThreadId(28) lock wait 1.587s           <- the second 4,096 import queued
  stage_sheet 83ms, measure 1.28s, build 1.54s ok=true
ThreadId(29) lock wait 1.487s           <- the 4,097 refusal queued
  import_connection 3.7ms, build 5.8ms ok=false
confirm 4097 took 1.4935s               <- 99.6% lock wait
refused after 1.49s against a 1.65s confirm, so the sheet was staged first
```

Serial run (`--test-threads=1`, 2 of 2 green): `lock wait 250ns`, `build 6.3ms ok=false`, `confirm 4097 took 7.3ms`.

Without instrumentation, 8 runs of the unfixed test locally went red 2 times out of 8 (lock order is a race). This Mac usually lets the other test's import go first, which is why earlier gates passed here. With the fix, 8 of 8 runs were green.

The refusal's own path takes about 6 ms: it opens the DuckDB file (about 4 ms), checks the workbook, reads row 1, and `sheet_width` rejects it. Nothing is created or staged, and `measure` never runs.

### Candidates the brief listed

| Candidate | Verdict | Evidence |
|---|---|---|
| DuckDB extension autoload, install or network | ruled out | `import_connection` takes 3.7 ms. The refusal's whole build takes 6 ms, with no network-sized gap. |
| debug-build xlsx parse | ruled out | Only row 1 is read before the cap; the refusal's build takes 6 ms in debug. |
| T5's two-phase measure before the cap | ruled out | `measure` runs only after `stage_sheet` returns. In the refusal, `build` fails before any `measure` line is logged. |
| staging or copying the upload | ruled out | The cap fires before `CREATE TABLE`. The existing no-cache assertion holds. |
| engine creation | ruled out | The confirm's engine is created after the import. The refusal errors inside the import. |
| tempdir or antivirus cost on Windows | not the cause | Windows is just slower per import (about 10 s). The ratio between the two times is the lock, not the filesystem. |

## Fix (test only)

`crates/quark-core/tests/wide_sheet_confirm.rs`: both tests take `static SERIAL: tokio::sync::Mutex<()>` first. This is the pattern `tests/perf_acceptance/main.rs` already uses. Now the refusal is timed with no import from another test in flight, so it measures only its own work. The bound (`elapsed < staged / 2`) and the no-cache check are unchanged.

I made no production change. The width cap is already the first check after row 1, so there is no "work before the cap" to move. The 10 s was a wait on a shared lock, outside the refusal path.

**Flag for the orchestrator (not changed, out of scope):** in production, a refusal, or any small import, also waits behind any concurrent workbook import, because `IMPORTING` is process-wide. Its comment says it exists so that "two callers never share one partial file". Partial paths are per key, so a per-key lock would be enough for that purpose. But the global lock probably also caps peak memory: one import peaks at about 1.4 GB (L47, L54). Changing it is a memory and product decision, so it needs a ruling.

## The Windows warning

The "generated 1 warning" is not in the test file. The log, lines 1246–1250, shows:

```
warning: linker stdout: LINK : warning LNK4098: defaultlib 'LIBCMT' conflicts with use of other libs
  = note: `#[warn(linker_messages)]` on by default
warning: `quark-core` (test "wide_sheet_confirm") generated 1 warning
```

Every later target reports the same warning as "(1 duplicate)": lib test, read_pool, the dev-server binary, and others. `wide_sheet_confirm` is only the first target linked. The warning comes from the MSVC link of DuckDB's static library, so the test file has nothing to fix. If it should go, the options are a `/NODEFAULTLIB:libcmt` link argument for Windows or allowing `linker_messages`. Both are build-config changes outside this brief, so they need a ruling.

## Gate

- `docs/loop/gate.sh quick sparse_sheet_of workbook_import`: **GATE PASSED** (build, fmt, clippy; 2 + 17 tests).
  - The brief's `wide_sheet` filter matches no test name; it is the file's name. The gate fails it with "filter 'wide_sheet' matched no passing test", so I left it out. `sparse_sheet_of` covers both tests in the file.
- `cargo test -p quark-core --locked`: all green, 0 failures (lib: 598 passed, 1 ignored).

## Diff

`crates/quark-core/tests/wide_sheet_confirm.rs`, 7 lines added: a header comment explaining `SERIAL`, `use tokio::sync::Mutex`, `static SERIAL`, and `let _serial = SERIAL.lock().await;` at the start of each test.
