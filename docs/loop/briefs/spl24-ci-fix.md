# SPL-24: CI fix for T10's tests swept into the T10a commit

Read `docs/loop/briefs/_rules.md` first, then ledger row L125, which is binding.

**Task:** edit exactly three test files. Don't touch any other file: the tree has T10b's work in it, uncommitted and unreviewed.
1. `crates/quark-core/src/runtime/engine/tests/workbook_attach.rs`: add `#[ignore = "SPL-24 T10: red until workbook nodes attach their cache"]` to `workbook_node_reads_its_sheets_from_the_attached_cache`.
2. `crates/quark-core/tests/workbook_node_footprint.rs`:
   - add the same kind of ignore to `workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb`;
   - `cfg`-gate the macOS-only items (`footprint`, `ROWS_PERF`, `TODAY_MB_PER_NODE`, `CAP_MB_PER_NODE`, and anything else only the macOS perf test uses) to `target_os = "macos"`, so no other OS reports dead code.
3. `crates/quark-core/src/runtime/sources/tests/workbook.rs:194`: the `cache` variable is unused off Unix. Gate it, or its use, to match. Don't change any assertion.

**Verify:**
- `cargo clippy -p quark-core --all-targets --locked -- -D warnings` on the host.
- The same for `--target x86_64-pc-windows-msvc` and `--target x86_64-unknown-linux-gnu`. Add each target with `rustup target add`, and remove it afterwards. Watch the disk rule: if cross-checking needs a C toolchain that isn't installed, say so and do what you can.
- `docs/loop/gate.sh quick workbook_attach workbook_node_footprint deleting_a_workbook_node`.

**Report:** one line with `hc send`, then `docs/loop/reports/spl24-ci-fix.md`, listing the files you changed.
