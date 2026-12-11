# SPL-25 architecture fix: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report.

**Scope:** the uncommitted diff. It removes the `crate::features` imports from `crates/quark-core/src/runtime/sources/tests.rs` and drives `register_source` through runtime-level fixtures. See `docs/loop/briefs/spl25-arch-fix.md` and `docs/loop/reports/spl25-arch-fix.md`.

Check:
- the two `catalog_is_free_while_register_source_*` tests still cover the same debts (#37: the drop and `queue_import` under the catalog lock), and would fail on a regression;
- the architecture rule isn't weakened or dodged;
- fixtures aren't duplicated needlessly.

Run `docs/loop/gate.sh quick catalog_is_free_while register_source`.

**Report** `docs/loop/reports/spl25-arch-review.md`: findings ranked P0, P1 or P2, the gate result, and a verdict: `ship` or `fix`.
