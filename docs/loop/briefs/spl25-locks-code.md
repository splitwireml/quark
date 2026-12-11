# SPL-25 locks, step 2: code

Read `docs/loop/briefs/_rules.md` first, then the tests worker's report at `docs/loop/reports/spl25-locks-tests.md`.

**Task:** make the three `catalog_is_free_while_*` tests pass by moving the slow work out of the catalog lock:
- `register_source` (`crates/quark-core/src/runtime/sources.rs`) drops the old workspace engine and calls `queue_import` only after it releases the catalog lock.
- `source_path` (`crates/quark-core/src/features/sources/attach.rs`) clones what it needs, releases the lock, then canonicalizes.

Keep behaviour identical otherwise. Watch for races the move opens: a source removed or replaced between the release and the import, or a second register_source for the same id. Handle them the way the L3 open and remount path does (`runtime/engines.rs`), and add a test for any race you close.

Do not change the tests or the pause-point seam, except to add a test.

**Gate:** `docs/loop/gate.sh quick catalog_is_free_while register_source source_path`. It must pass, and clippy must be clean with `--all-targets`.

**Report** `docs/loop/reports/spl25-locks-code.md`: what changed (files and functions), the races considered and how each is handled, and the gate output tail.
