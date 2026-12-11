# SPL-23 batch 2b: import memory code

Worker `spl23-b2b-code`. Binding: L47–L49, L51–L52, the code brief, `_rules.md` and the tester report.
Branch `rust-desktop/macos-backlog`. No commit, remote, Linear or credential changes; no agents started.

**Outcome:** implementation and required gates complete. N1 and P1-c meet the original memory target.
The maximum-width residual is accepted by L52 at 2.083 GiB RSS and 1.943 GiB footprint.
Its HTTP confirmation did not complete before the RSS watchdog stopped it; no full-import
completion claim is made for that case. Independent review remains next.

## Changes

- `workbook.rs`: the existing staging seam now uses its text budget. `sheet_width` uses checked
  subtraction/addition and rejects widths above 16,384 before names, SQL, declared types or
  per-column values are allocated. Exact boundary `XFD` remains accepted.
- `workbook/cells.rs`: the existing preflight state machine checks raw cell `r` attributes
  before calamine reads them, including later rows. Column letters use checked base-26 arithmetic
  and reject columns past `XFD`. Dimension endpoints get the same check because calamine parses
  those before the first cell too. This closes debug overflow and release wrapping.
- `workbook/rows.rs`: moved the existing row reader here by responsibility, keeping production
  files under the architecture cap. Each encountered value spends the per-sheet allowance before
  the reader clones it. Lookahead is charged once, on first read; headers count too.
- `workbook/text.rs`: the counter uses borrowed string byte lengths, including every shared-string
  reference. It renders numeric/error cells to measure their short text. It returns the existing
  typed `WorkbookTooLarge` on overflow; the existing node-open mapping makes this HTTP 422.
  The cap is 2 GiB per sheet, reset for each staging call (L48). It also counts consumed text
  outside the eventual staging rectangle and its lookahead; it never counts a shared-string
  reference merely once because the underlying string is shared.
- `workbook_import.rs`: the import connection sets `memory_limit = '2GiB'` and keeps
  `configure_spill`, which creates and sets `temp_directory` to the chosen cache's `duckdb-tmp`.
- `workbook_import::measure`: queries at most 64 columns at a time (L51), bounding the
  aggregate query and its DuckDB optimizer state without lowering the 16,384-column limit.
  Normal sheets up to 64 columns still use one scan; wider sheets use one scan per batch.
- Added SEC-18 to `docs/security/threat-model.md`, marked fixed in batch 2b.

The tester's assertions remain intact. Added four checks: UTF-8 header byte accounting with
an exact fit, overflowing/out-of-range dimension references, the configured spill directory, and type/order preservation across a 70-column batch boundary.
The existing OLE route assertion passes without a production change.

## Debug-server RSS and footprint

| Repro | File bytes | Upload / confirm | Peak RSS bytes (GiB) | Peak footprint bytes (GiB) | Outcome |
|--|--:|--|--:|--:|--|
| N1 | 2,612 | 201 / 200 | 558,350,336 (0.520) | 528,352,216 (0.492) | PASS |
| P1-c | 1,236 | 201 / 422 | 36,732,928 (0.034) | 9,126,488 (0.008) | PASS |
| wide-sparse | 1,236 | 201 / UNKNOWN | 2,236,317,696 (2.083) | 2,085,998,432 (1.943) | Accepted exception, L52; watchdog stopped |

The final table is from the rebuilt debug binary after the bounded-query change. Each case
used fresh `final-*` data/cache directories. `/usr/bin/time -l` measured the whole server process
lifetime. Both RSS (`maximum resident set size`) and macOS footprint (`peak memory footprint`)
are reported in bytes and binary GiB.

N1 confirmed successfully; P1-c returned 422 with `{"detail":"Workbook is too large to open"}`.
Those servers then shut down cleanly with exit 0. The maximum-width run was stopped by the
2 GiB RSS watchdog after **15.80 s real / 17.20 s user**, and the client saw a dropped connection.
That run's completion status is `UNKNOWN`, not HTTP rejection. L52 explicitly accepts the
measured maximum-width residual and ends appender investigation. **No appender changes were made.**

Before batching, the wide run ended abnormally after **531.73 s**, with **2,075,639,808 B RSS**
but **182,372,684,952 B footprint** (about 170 GiB). A one-second native sample placed its active
stack in `workbook_import::measure` → DuckDB `CommonSubExpressionOptimizer::CountExpressions`
and `Expression::Hash`. L51 authorized bounded column batches; the final table supersedes the
orchestrator's earlier addendum. The later watchdog stop is disclosed rather than being called
a successful complete import.

Repro inputs were made in this session's scratchpad using the `build` and `sst_refs` definitions
from the recheck-2 generator named in `spl23-b2-recheck2.md`:
`/private/tmp/claude-501/s/817608604989/scratchpad/probe/gen.py`.
N1 uses `sst_refs(2, 32, (1 << 20) - 64)`: 32 inline header cells and two rows of 32 references
to a single shared string. It reproduces the original 2,612-byte input. The sparse cases use
`build` with sheet data `<row r="1"><c r="A1"><v>1</v></c><c r="LAST"><v>2</v></c></row>`,
where `LAST` is `ZZZZ1` or `XFD1`, inside the generator's `HEAD`/`TAIL`.

Input SHA-256 (the same files were used for the final run):

```text
N1.xlsx           7bf3b473768f3b0bdc0a6d3ad104eba23fa04599940a4fd786bf2463b4b42075
P1-c.xlsx         16334b019be73d1bd047b972174361ff037ca35f524ea8837826c5d8f4f2f46b
wide-sparse.xlsx  076ffef09ef880dd6703521c7b0d6c9690b955008a139a8ecee79b0933ab9345
```

Measurement command shape:

```sh
/usr/bin/time -l target/debug/quark-dev-server \
  --data-dir <scratch>/final-CASE/data --cache-dir <scratch>/final-CASE/cache --port 0
# POST multipart file to /api/nodes/upload; then POST {"sheets":["Sheet1"]}
# to /api/nodes/upload/{id}/confirm. SIGINT after a response; RSS watchdog above 2 GiB.
```

## Gates

All cargo commands used rustup's PATH and `CARGO_INCREMENTAL=0`; no release build.
The following gates ran **after** the bounded-query change. No Rust source changed afterward.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
docs/loop/gate.sh quick workbook::tests::memory:: \
  the_import_connection_limits_duckdb_memory \
  the_import_connection_spills_under_the_cache_directory \
  typed_measures_keep_column_order_across_batches \
  ole_workbook_upload_is_422 workbook_check oversized_workbook
cargo test -p quark-core --lib --locked -- runtime::cache::workbook features::workbooks runtime::sources
cargo test -p quark-core --locked
cargo build -p quark-core --bin quark-dev-server --locked
```

Quick gate: exit 0. Output excerpts (zero-match outputs from unrelated test binaries omitted):

```text
== fmt
== clippy
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.07s
== architecture
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
== test workbook::tests::memory::
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 495 filtered out; finished in 0.05s
== test the_import_connection_limits_duckdb_memory
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 501 filtered out; finished in 0.11s
== test the_import_connection_spills_under_the_cache_directory
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 501 filtered out; finished in 0.01s
== test typed_measures_keep_column_order_across_batches
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 501 filtered out; finished in 0.25s
== test ole_workbook_upload_is_422
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 501 filtered out; finished in 0.03s
== test workbook_check
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 476 filtered out; finished in 9.77s
== test oversized_workbook
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 499 filtered out; finished in 10.06s
== GATE PASSED
```

Focused workbook/source group: exit 0, 79 passed, 0 failed, 423 filtered out (10.25 s).

Full `quark-core`: exit 0, **551 passed, 0 failed, 17 ignored** across all targets;
502 library tests, 4 dev-server tests, 11 architecture checks and 34 other integration tests.
The 17 ignored tests are the suite's existing opt-in performance acceptance cases.
Library result and final tail:

```text
test result: ok. 502 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.45s
     Running tests/time_zones.rs (target/debug/deps/time_zones-10f8565642db8700)

running 5 tests
test session_zone_reads_offsetless_timestamptz ... ok
test default_zone_is_set ... ok
test default_zone_matches_the_machine ... ok
test date_trunc_and_strftime_use_the_session_zone ... ok
test icu_is_loaded ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

   Doc-tests quark_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

Debug server build: exit 0, `Finished dev profile [unoptimized + debuginfo]` in 5.04 s.
`git diff --check` passed.

## Limits and cleanup

The 2 GiB cell-text budget measures logical text bytes, not every copy or all process memory.
DuckDB's memory limit bounds its managed memory; it is not an absolute process RSS cap.
L52 accepts the observed maximum-width cost and defers column-group staging to SPL-24.
The watchdog stopped the wide case before a response, so full-width import completion remains
unobserved. Spill-directory configuration was asserted; the tests do not force a spill at the
2 GiB limit. Release builds and the full cross-stack gate were not requested or run.

All probe servers stopped. All session scratch files, including repro workbooks, logs,
cache/data directories and the native sample, were deleted after the measurements and gate
excerpts were copied here. Finished helper-program terminals were removed. Parent-owned files
and the original reviewer generator were left untouched.
