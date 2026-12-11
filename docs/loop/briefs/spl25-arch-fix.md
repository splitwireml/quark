# SPL-25: fix the layering break in the lock tests

Read `docs/loop/briefs/_rules.md` first. The architecture test (`cargo test -p quark-core --test architecture`, `crates/quark-core/tests/architecture.rs`) fails at HEAD: `crates/quark-core/src/runtime/sources/tests.rs` imports `crate::features` twice. The runtime layer must not depend on features (design §4.4). Commit `146ec96` added those tests (`catalog_is_free_while_register_source_*`). See `docs/loop/reports/spl25-small-review.md`.

**Task:** make the architecture test pass without weakening it, and keep both `catalog_is_free_while_register_source_*` tests meaningful. They must still fail if `register_source` holds the catalog lock while it drops the old engine or queues the import. Options:
- drive `register_source` directly through runtime-level fixtures, without `attach_database`;
- or move the tests to a features-level test module, where importing features is allowed.

Pick the simpler one. Prove the tests still go red: temporarily move the drop and `queue_import` back under the lock, then revert.

**Gate:** `docs/loop/gate.sh quick catalog_is_free_while register_source`. The architecture target now runs automatically.

**Report** `docs/loop/reports/spl25-arch-fix.md`: the change, the red proof, and the gate tail.
