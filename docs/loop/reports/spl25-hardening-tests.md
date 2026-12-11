# SPL-25 test hardening, step 1: red evidence

Worker: spl25-hardening-tests. Machine: this Mac, `hw.ncpu` = 10, so `reader_count()` = (10/2).clamp(2,4) = **4**.
Toolchain: rustup cargo. Each run used the prebuilt test binary under a 60 s watchdog
(`zsh` loop + `kill -9`; the Mac has no `timeout`). Note for later workers: `perl -e 'alarm 60; exec cargo test …' | tail`
does not work as a watchdog, because the orphaned test binary keeps the pipe open (that run sat for 7 min).

Baseline, all three green: `panic_does_not_wedge_the_engine` 0.04 s, `cache_locks_are_free_while_a_page_runs` 0.03 s,
`dropped_request_frees_only_its_reader` 0.87 s.

Every mutation was reverted with `git checkout <file>`. `git status` afterwards shows only the orchestrator's own
`docs/loop/ledger.md`, `docs/loop/workers-log.md` and `docs/loop/briefs/spl25-lint-code.md`. No production or test file changed.

## 1. #46 `panic_does_not_wedge_the_engine` (routes/tests.rs:193)

### Finding first: the test does not touch the lock it guards
The panic route poisons `engine.primary()`. The follow-up request is a **dataset** page. In `run_page`, `engine.primary()`
is taken only when `resolved.plain_sql` is `Some`, which means SQL targets only. So the dataset page never locks primary.
A temporary `eprintln!` probe in `Engine::primary()` confirmed it: one call, from the panic route, and none from the follow-up.

**Mutation M1 alone (wedge the poisoned lock): the test still passes, 0.04 s. That is a false pass, not a hang.**

```diff
diff --git a/crates/quark-core/src/runtime/engine.rs b/crates/quark-core/src/runtime/engine.rs
index 7abe28b..064acde 100644
--- a/crates/quark-core/src/runtime/engine.rs
+++ b/crates/quark-core/src/runtime/engine.rs
@@ -64,7 +64,13 @@ pub struct Engine {
 
 /// Locks `mutex`, recovering its data if a panicking thread poisoned it.
 pub fn lock_recovering<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
-    mutex.lock().unwrap_or_else(PoisonError::into_inner)
+    // MUTATION #46: a poisoned lock is never acquired again (wedge).
+    loop {
+        if let Ok(guard) = mutex.try_lock() {
+            return guard;
+        }
+        std::thread::yield_now();
+    }
 }
 
 impl Engine {
```

### Hang: M1 plus M1b (the follow-up page also locks primary)
M1b moves the existing `mounted` read out of the `Some(sql)` arm, so every page locks primary. This is a plausible
refactor, and it is what makes the follow-up depend on the poisoned lock.

```diff
diff --git a/crates/quark-core/src/features/pages/service.rs b/crates/quark-core/src/features/pages/service.rs
index 7a7604a..aab4927 100644
--- a/crates/quark-core/src/features/pages/service.rs
+++ b/crates/quark-core/src/features/pages/service.rs
@@ -68,17 +68,16 @@ pub fn run_page(
         || !request.sorts.is_empty()
         || !request.dedupe_columns.is_empty();
     // A scan with no controls reads its table or view as it is; a result table would only copy it.
+    // MUTATION #46b: read the mounted views for every target, so a dataset page locks primary too.
+    let mounted: Vec<ViewInfo> = engine
+        .primary()
+        .mounted
+        .values()
+        .flatten()
+        .cloned()
+        .collect();
     let is_plain = match &resolved.plain_sql {
-        Some(sql) => {
-            let mounted: Vec<ViewInfo> = engine
-                .primary()
-                .mounted
-                .values()
-                .flatten()
-                .cloned()
-                .collect();
-            is_plain_scan(request, sql, &mounted)
-        }
+        Some(sql) => is_plain_scan(request, sql, &mounted),
         None => !has_controls,
     };
     let result_key = stats_key(&built.ordered, &params);
```

Observed with M1 and M1b applied together: **HUNG**, still running when the 60 s watchdog killed it (65.3 s wall).
libtest printed `has been running for over 60 seconds`. With no watchdog it ran for 7 min until I killed it. It never fails.

### Suggested approach
- **Make the follow-up lock primary.** Use the SQL route (`/api/nodes/legacy/sql`, `SELECT a FROM data`), whose
  `plain_sql` path reads `primary().mounted`, or add a direct `engine.primary()` probe after the panic. Otherwise M1 stays a
  false pass. This is inferred from the code: I did not run M1 against an SQL follow-up.
- **Bound it.** Use `tokio::time::timeout(…, post_json(…))`. Caveat: the wedged work runs in `spawn_blocking`, and the
  runtime's drop at the end of `#[tokio::test]` may wait for that blocking thread, so a panic from the timeout could
  still hang during teardown. Verify that under M1 and M1b. If it does hang, build the runtime by hand and call
  `shutdown_background()`, or run the request on a detached `std::thread` and wait with `recv_timeout`.
- `catalog_free_during` does not fit directly. It probes `state.catalog()` only and relies on `set_pause_hook`.
  Its pattern does fit: a detached probe thread with `recv_timeout`, and `thread_finished(handle, deadline)` with
  detach on timeout.

## 2. PR #9 P2 `cache_locks_are_free_while_a_page_runs` (service/tests/results.rs:285)

### Mutation M2: hold the stats lock through the stats query, then re-lock it to insert (a permanent self-deadlock)
```diff
diff --git a/crates/quark-core/src/features/pages/service.rs b/crates/quark-core/src/features/pages/service.rs
index 7a7604a..7298524 100644
--- a/crates/quark-core/src/features/pages/service.rs
+++ b/crates/quark-core/src/features/pages/service.rs
@@ -111,7 +111,9 @@ pub fn run_page(
     };
 
     let key = stats_key(&built.relation, &params);
-    let cached = engine.stats().get(&key);
+    // MUTATION PR#9-P2: hold the stats lock through the stats query, then relock it to insert.
+    let mut _held = engine.stats();
+    let cached = _held.get(&key);
     let stats = match cached {
         Some(stats) => stats,
         None => {
```

Observed: **HUNG**, still running when the 60 s watchdog killed it (68.1 s wall). The mechanism: the page pauses in the
scan. The test thread blocks in `drop(engine.stats())` and cannot resume it. The page gives up after `GIVE_UP` (5 s),
then deadlocks re-locking `stats` on its own thread. The test thread waits forever, and `thread::scope` would join the
stuck page in any case. A lock held only for a while (released before the insert) is already reported after about 5 s.
Only a permanent hold hangs.

### Suggested approach
- **Take the three lock probes off the test thread.** Run them on a detached `std::thread` that sends on a channel,
  and wait with `recv_timeout(LOCK_PROBE)`, as `catalog_free_during` does. A probe that times out records "held" and
  resumes nothing. It still lets the page continue after `GIVE_UP`, and then fails the assert.
- **Bound the page thread.** Replace `thread::scope` with a detached `thread::spawn`, which needs the engine behind
  `Arc` or `'static`, and wait for it with `thread_finished(&page, deadline)` before `join`. A scoped thread is always
  joined, so a stuck page hangs the test whatever the loop does.
- **Shared watchdog.** One small `#[cfg(test)]` helper serves 1 and 2, for example `finishes_within<T: Send + 'static>(
  limit, f) -> Option<T>`, which spawns, waits with `recv_timeout` and detaches on timeout. Another option is to make
  `thread_finished` in `runtime/state/fixtures.rs` `pub(crate)` and reuse it. `catalog_free_during` itself is
  catalog-specific and does not fit either test.

## 3. #47 `dropped_request_frees_only_its_reader` (tests/read_pool.rs:152)

### Mutation M3: a dropped request never interrupts its query, so its reader stays busy for good
```diff
diff --git a/crates/quark-core/src/runtime/cancel.rs b/crates/quark-core/src/runtime/cancel.rs
index ec03605..a72cae8 100644
--- a/crates/quark-core/src/runtime/cancel.rs
+++ b/crates/quark-core/src/runtime/cancel.rs
@@ -107,7 +107,8 @@ impl CancelGuard {
 
 impl Drop for CancelGuard {
     fn drop(&mut self) {
-        if !self.is_armed {
+        // MUTATION #47: a dropped request never interrupts its query, so its reader stays busy.
+        if !self.is_armed || true {
             return;
         }
         self.ticket.is_cancelled.store(true, Ordering::SeqCst);
```

Observed: **false pass**, 3 runs out of 3: `ok`, finished in 5.76 s, 5.74 s and 5.72 s (baseline 0.87 s; the extra time
is teardown with an uninterrupted query). With 4 readers, two slow queries leave two idle readers. The quick page gets
one at once, so `waited < 1s` holds and `kept` stays pending.

### Suggested approach
Make the test independent of the reader count: start `reader_count()` slow queries, keep `n - 1` and drop 1, so that
every reader is busy and the quick page can run only on the freed one. `reader_count()` is `pub` in
`runtime/pool.rs`. Under M3 the quick page then waits for a lease that never comes, so the test needs a client-side
bound on `answer_of`, for example a read timeout or `finishes_within`, to fail rather than hang. It should also check
that every kept query is still pending, not only one.

## Gate list (test-name filters)
- `panic_does_not_wedge_the_engine`
- `cache_locks_are_free_while_a_page_runs`
- `dropped_request_frees_only_its_reader`

Neighbours worth keeping in the quick gate because they share the touched fixtures: `poisoned_engine_lock_recovers`,
`page_is_served_while_a_slow_query_runs` and `burst_of_requests_with_drops_never_deadlocks`.

## Mutation re-check for the code worker
After the fix: with M1 and M1b, test 1 must **fail** in a bounded time (and with M1 alone, once it uses the primary
path). With M2, test 2 must fail in a bounded time. With M3, test 3 must fail on this 10-core Mac.
