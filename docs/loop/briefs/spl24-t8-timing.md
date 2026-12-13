# SPL-24 T8: make the refusal's timing bound relative

Read `docs/loop/briefs/_rules.md` first, then ledger row L127, which is binding.

**Task:** edit only `crates/quark-core/tests/wide_sheet_confirm.rs`. The tree has other uncommitted work; don't touch any other file.
- In `sparse_sheet_of_4097_columns_is_refused_before_staging`, replace the fixed `Duration::from_secs(3)` bound with a relative one:
  - time a 4,096-column confirm in its own tempdir, using the existing `confirm_sheet_of`;
  - assert that the 4,097 refusal takes **under half** that time.
  - Keep the status, detail and no-cache assertions.
- Prove it isn't vacuous: in your head or in a scratch copy, a refusal that stages first takes about as long as the confirm, so it fails the bound.
- Update the purpose comment.

**Verify:**
- `docs/loop/gate.sh quick sparse_sheet_of`;
- `cargo clippy -p quark-core --all-targets --locked -- -D warnings`.

**Stage nothing and commit nothing.**

**Report:** one line with `hc send`.
