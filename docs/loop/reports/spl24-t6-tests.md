# SPL-24 T6 tests: CSV encoder rewrite

Worker `spl24-t6-tests`. No production code changed.

## Files
- `tests/test_csv_export_parity.py` (new). The byte-identity test runs in CI's Rust pytest job (`QUARK_TEST_BACKEND=rust`). It is `rust_only`, so the Python-only job skips it.
- `crates/quark-core/tests/perf_acceptance/csv_encode.rs` (new) adds the `#[ignore]` cap. `main.rs` gains `mod csv_encode;` and one line in the header comment.

## Byte identity (green today, must stay green)
- **Pattern.** It follows `tests/backend_client.py`. A module fixture starts the Python app in-process (`TestClient(create_app(...))`) and the Rust dev server (`make_client` under `QUARK_TEST_BACKEND=rust`). The test posts the same `/api/exports` CSV request to both and asserts `response.content` is equal. The expected side is therefore `backend/app.py`'s own `csv.writer` path, not a re-implementation of it.
- **31 parametrised cases:**
  - NULL, including a NULL-only row and a single empty field.
  - Text: quotes, commas, CR, LF and CRLF; leading and trailing spaces; Latin, CJK and astral Unicode; every formula prefix, including TAB and CR; illegal XML chars, including U+FFFE.
  - DOUBLE: ±0.0, 1e15, 1e16, 9999999999999998.0, 1e-5, 1e-4, subnormal, max, NaN and ±inf. REAL as well.
  - Integers: TINYINT through UINTEGER, the BIGINT 1e15 boundary, i64 min and max, u64 max, HUGEINT and UHUGEINT min and max.
  - DECIMAL (4,1), (9,2), (18,3) and (38,10).
  - DATE from 0001 to 9999.
  - Timestamps: TIMESTAMP with and without micros, TIMESTAMP_S, TIMESTAMP_MS and TIMESTAMP_NS, and TIMESTAMPTZ at +00, +05:30 and -08.
  - TIME and TIMETZ.
  - INTERVAL: zero, negative, micros, month and year.
  - BLOB, including empty.
  - Lists of ints, text, doubles (with -0.0, NaN and inf), dates, timestamps, intervals, decimals and big ints.
  - Struct (nested), MAP, UUID, ENUM and JSON.
  - A header with a comma, a quote, a formula, a newline and an emoji, plus a mixed multi-column row.
- **Today's divergences: none.** All 31 cases are byte-identical, so `RUST_TODAY` (the pinning dict) is empty. If a kind diverges during the rewrite, the rewrite is wrong; nothing may be pinned to hide it.
- **Note on -0.0.** DuckDB folds the literal `-0.0` to `0.0`, so the cases cast `'-0.0'::DOUBLE`. The output really contains `-0.0`.
- **Timezone.** TIMESTAMPTZ and TIMETZ render in the machine's local zone (+04:00 here, UTC on CI). The two backends share the environment, so the comparison is zone-independent, but CI only exercises UTC.
- **Teeth.** As a mutation, I dropped `'\r'` from `csv_line`'s quote set and rebuilt the dev server: the `text` case went red. I then restored the file with `git checkout`.

## Perf (red today)
- `csv_export_with_the_buffered_encoder_meets_its_cap` checks the spec §9 CSV export of 2M rows: median of 3, cap **1.6 s**.
- Today, in the perf profile on this Mac, idle: **2424.9 ms**, FAILED, as expected.
- `target/perf` was deleted afterwards. 15 GiB is free.

## Gate list
1. `docs/loop/gate.sh quick csv_`: fmt, clippy, architecture and the existing CSV unit tests. It passes today.
2. `cargo build -p quark-core --bin quark-dev-server --locked && QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_csv_export_parity.py`: 31 pass. The dev server must be rebuilt after the code change, or the test runs the stale binary.
3. Perf (idle, perf profile): `cargo test -p quark-core --profile perf --locked --test perf_acceptance -- --ignored --nocapture csv_export_with_the_buffered_encoder_meets_its_cap`. It is red at 2425 ms against the 1.6 s cap. Delete `target/perf` afterwards.
