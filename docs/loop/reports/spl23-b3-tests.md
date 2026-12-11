# SPL-23 batch 3 (shell start-up): failing tests

Worker: spl23-b3-tests. No production logic changed. Nothing committed.

## Files

| File | What |
|---|---|
| `crates/quark-core/src/http/serve.rs` | New. Stubs `serve`, `open_file_target`, and the const `HEADER_READ_TIMEOUT` = 10 s (L33). |
| `crates/quark-core/src/http/serve/tests.rs` | New. SEC-8 tests. |
| `crates/quark-core/src/http/mod.rs` | Adds `pub mod serve;`. |
| `src-tauri/src/csp.rs` | New. Stub `desktop_csp`. |
| `src-tauri/src/csp/tests.rs` | New. SEC-4 tests. |
| `src-tauri/src/lib.rs` | Adds `mod csp;`. Nothing else changed. |

## Stubs (signatures the code worker must keep)

```rust
// crates/quark-core/src/http/serve.rs
pub const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
pub async fn serve(listener: tokio::net::TcpListener, app: Router, header_read_timeout: Duration,
                   shutdown: impl Future<Output = ()> + Send + 'static) -> std::io::Result<()>;
    // stub: axum::serve(listener, app).with_graceful_shutdown(shutdown), timeout ignored
pub fn open_file_target(soft: u64, hard: u64, os_cap: u64) -> Option<u64>;
    // stub: None

// src-tauri/src/csp.rs
pub(crate) fn desktop_csp(base: &str, port: u16, is_debug: bool) -> String;
    // stub: base unchanged; #[allow(dead_code)] until it is called in run(). Remove the allow then.
```

`serve` takes a `shutdown` future so the dev server can keep its ctrl-c shutdown. The Tauri shell passes `std::future::pending()`.

## Tests

**SEC-8** (`http::serve::tests`)
- `serve_closes_a_connection_that_sends_nothing`: serves the `secure`d router with a 200 ms timeout, connects and sends nothing. Within 2 s the read must return EOF (or a connection reset). The close must also not come before half the timeout. **Fails.**
- `serve_still_answers_a_prompt_request`: a full authenticated `GET /ping` still gets `200 pong`. This guards against a serve function that closes everything. Passes now and must keep passing.
- `open_file_target_raises_the_soft_limit_to_the_hard_limit`, with `(256, 4096, 10240)`, expects `Some(4096)`. **Fails.**
- `open_file_target_caps_an_unlimited_hard_limit`, with `(256, u64::MAX, 10240)`, expects `Some(10240)`. **Fails.**
- `open_file_target_never_lowers_the_soft_limit` passes, and must keep passing.

**SEC-4** (`csp::tests`). These read the real CSP from `tauri.conf.json` through `include_str!`.
- `release_policy_names_only_the_bound_port`: `connect-src` is exactly `'self' http://127.0.0.1:54321`, and the policy contains no `127.0.0.1:*` and no `:*` at all. **Fails.**
- `debug_policy_also_allows_the_vite_dev_origin`: `connect-src` contains `'self'`, the bound port, `http://localhost:5173` and `ws://localhost:5173` (for HMR). **Fails.**
- `policy_keeps_every_other_configured_directive`: every directive except `connect-src` matches the configured one, in both modes. Passes now and must keep passing.
- `release_policy_leaves_out_the_vite_dev_origin`: a release policy contains no `5173`. Passes now and must keep passing.

**Default I chose, for the ledger:** the debug `connect-src` names `ws://localhost:5173` explicitly. Older WebKit doesn't match `ws:` under `'self'`.

## Failure output

```
test http::serve::tests::open_file_target_never_lowers_the_soft_limit ... ok
test http::serve::tests::open_file_target_caps_an_unlimited_hard_limit ... FAILED   left: None  right: Some(10240)
test http::serve::tests::open_file_target_raises_the_soft_limit_to_the_hard_limit ... FAILED   left: None  right: Some(4096)
test http::serve::tests::serve_still_answers_a_prompt_request ... ok
test http::serve::tests::serve_closes_a_connection_that_sends_nothing ... FAILED
  panicked at crates/quark-core/src/http/serve/tests.rs:42:9: an idle connection was still open after 2s
test result: FAILED. 2 passed; 3 failed

test csp::tests::release_policy_leaves_out_the_vite_dev_origin ... ok
test csp::tests::policy_keeps_every_other_configured_directive ... ok
test csp::tests::release_policy_names_only_the_bound_port ... FAILED
  panicked at src-tauri/src/csp/tests.rs:41:5: default-src 'self'; connect-src 'self' http://127.0.0.1:*; img-src ...
test csp::tests::debug_policy_also_allows_the_vite_dev_origin ... FAILED
  panicked at src-tauri/src/csp/tests.rs:75:9: http://127.0.0.1:54321 in default-src 'self'; connect-src 'self' http://127.0.0.1:*; ...
test result: FAILED. 2 passed; 2 failed
```

`cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` and the `architecture` test all pass with the stubs in place.

## Gate list

```
docs/loop/gate.sh quick http::serve::tests csp::tests
```

`http::serve::tests` matches 5 tests in `quark-core`, and `csp::tests` matches 4 in `quark`.

## Notes for the code worker

**SEC-8, `serve`.**
- Build each connection with `hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())`, then `.http1().timer(TokioTimer::new()).header_read_timeout(d)`, then `serve_connection_with_upgrades(TokioIo::new(stream), TowerToHyperService::new(app))`.
- `hyper-util` 0.1.21 and `hyper` 1.11.1 are already in `Cargo.lock`. Add `hyper-util` as a direct dependency with the features `server`, `http1`, `tokio` and `service`, plus `server-auto` if you use `auto`.
- In hyper 1.11 the timer starts on the first `poll_read_head` (`proto/h1/conn.rs:219`), so an idle new socket is covered. Without `.timer(...)` the timeout does nothing.
- An accept error such as EMFILE must not end the loop. Log it, sleep briefly and continue, as axum does.
- Switch both callers: `src-tauri/src/lib.rs:73` and `crates/quark-core/src/bin/quark-dev-server.rs:74`.

**SEC-8, RLIMIT.**
- The workspace has `unsafe_code = "deny"`, so `libc::setrlimit` is out. Use `rustix::process::{getrlimit, setrlimit, Resource::Nofile}`. rustix 1.1.5 is in the lock; the `process` feature is needed.
- On macOS, `os_cap` = `OPEN_MAX` (10240), because macOS rejects a soft limit above `kern.maxfilesperproc`. On other OSes, use `u64::MAX`. rustix maps `RLIM_INFINITY` to `None`, so treat that as `u64::MAX`.
- Call it at the start of `run()` and in the dev server's `main`. A failure only logs a warning.
- **Seam:** only the pure target function has a cheap seam, and it is tested. That the raise is actually *attempted* at start-up has no cheap seam. Testing it would mean lowering the soft limit inside the shared test process, which could starve parallel tests of descriptors. Leave it to review.

**SEC-4.**
- In `run()`, bind the listener first. Then call `let mut context = tauri::generate_context!();` and `context.config_mut().app.security.csp = Some(Csp::Policy(desktop_csp(base, port, cfg!(debug_assertions))))`, with `base` read from the existing config's csp.
- Pass the listener and port into `start`; `setup` can capture them in a closure.
- Remove the `#[allow(dead_code)]` on `desktop_csp`.

**SEC-4 self-test (only in the bundled app; not built here).**
- In `self_test.rs` `SCRIPT`, before the final `POST /api/self-test`:
  - Register `document.addEventListener('securitypolicyviolation', e => …)`, matching `e.effectiveDirective === 'connect-src'` and a `blockedURI` on the other port.
  - Then `fetch` a different loopback port: take `base`'s port minus 1, or plus 1 if that is 0, and `.catch(() => {})` the rejection.
  - Await the violation with a short timeout, about 3 s. If none arrives, throw, so the POST never happens and the self-test times out with exit 1.
  - Today the CSP allows the fetch: it fails with connection refused, but no violation fires, so the check fails as SEC-4 requires.
- **Can it be checked locally on macOS?** Yes, but only on a *bundled* build.
  - Tauri applies the CSP to its custom-protocol assets. `cargo tauri dev` and a plain `cargo run` load `devUrl` from Vite without that CSP, so the check would always fail there.
  - Locally: `node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --bundles app`, then `QUARK_SELF_TEST=1 QUARK_DATA_DIR=<tmp> target/debug/bundle/macos/Quark.app/Contents/MacOS/quark`. Exit 0 means it passed.
  - That is a debug bundle, not a release build, but it costs disk (L37, L43), so it needs the orchestrator's go-ahead. Otherwise CI's bundle job (`ci.yml:107-114`) runs it.
