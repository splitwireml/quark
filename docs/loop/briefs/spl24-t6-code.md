# SPL-24 T6, CSV encoder rewrite: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: R4 and T6;
- ledger rows L104, L105 and L111, which are binding;
- `docs/loop/reports/spl24-t6-tests.md`.

**Task:** make CSV export encode each cell straight into one reused output buffer.
- No `Vec<Option<String>>` per row, and no new String per line.
- Format floats without `format!("{x:e}")` round trips where the stdlib can write into the buffer directly. Keep `python_float_repr`'s output byte-identical.
- Raise the `BufWriter` in `exports/service.rs` from 8 KiB to 1 MiB.

Files: `features/exports/csv.rs`, `shared/encode/export/csv.rs`, `shared/literal.rs` and `exports/service.rs`, plus their tests. Don't add dependencies.

Bytes must not change. The 31-case parity test is the contract; don't edit it. If another caller shares a function you change (for example `shared/literal.rs` used by SQL literals or JSON), keep its output for that caller identical, or leave the old function in place for it.

**Gate:**
- the three commands in the tests report, in order, rebuilding the dev server before the parity test. One perf build only; keep at least 8 GiB free, and delete `target/perf` afterwards;
- `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl24-t6-code.md`, with the before and after perf figures, and the share of time left in encoding if you profile it cheaply.
