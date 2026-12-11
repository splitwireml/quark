# SPL-25 locks, step 1: failing tests

Read `docs/loop/briefs/_rules.md` first.

**Task:** write tests that FAIL on the current code for two catalog-lock debts (see `docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md` items 37 and 48, and spec §2: "the catalog lock is never held while a query runs"):

1. **#37:** `register_source` (`crates/quark-core/src/runtime/sources.rs`) drops the old workspace engine and calls `queue_import` while it holds the catalog lock.
2. **#48:** `source_path` (`crates/quark-core/src/features/sources/attach.rs`) calls `canonicalize` (filesystem syscalls) while it holds the catalog lock.

Each test shows that the catalog lock is free during the slow part. For example, a hook or instrumented drop or import stalls, and another catalog call must finish inside a bounded time. Each test has a watchdog: it fails, it never hangs. Look at how `cache_locks_are_free_while_a_page_runs` (`features/pages/service/tests/results.rs`) and the L3 open and remount tests do it, and reuse their helpers. A test-only seam is fine if it's `#[cfg(test)]` and minimal.

Do not fix the code. Confirm each new test fails for the right reason.

**Report** `docs/loop/reports/spl25-locks-tests.md`:
- the test names, with file and line;
- the failure output for each (trimmed);
- any seam you added;
- the **gate list**: the exact test-name filters for `gate.sh quick`.
