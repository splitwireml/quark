# SPL-23 batch 3 (shell start-up): code

Worker: spl23-b3-code. Nothing committed. Tests unchanged.

## Changes

| File | What |
|---|---|
| `crates/quark-core/src/http/serve.rs` | `serve`: an accept loop over hyper's `http1::Builder` with `.timer(TokioTimer)` and `.header_read_timeout(d)`, serving the `Router` through `TowerToHyperService`. It returns when `shutdown` resolves. Accept errors never end the loop: errors where the peer gave up (refused, aborted, reset) are skipped, and any other error, such as EMFILE, is logged and followed by a 1 s sleep, as axum does. `open_file_target` = `hard.min(os_cap)` if that is above `soft`. `raise_open_file_limit()` (unix only): rustix `getrlimit`/`setrlimit` on `Nofile`, with `os_cap` 10240 on macOS and `u64::MAX` elsewhere, and `None` read as `u64::MAX`. A failure only logs a warning. |
| `crates/quark-core/Cargo.toml`, `Cargo.lock` | Direct deps: `hyper` 1.11 (`http1`, `server`), `hyper-util` 0.1.21 (`tokio`, `service`) and, on unix only, `rustix` 1.1.5 (`process`). All three were already in the lock, so the lock only gains 3 dependency lines. |
| `crates/quark-core/src/bin/quark-dev-server.rs` | Calls `raise_open_file_limit()` after tracing init. Serves through `serve(..., HEADER_READ_TIMEOUT, ctrl_c)`. |
| `src-tauri/src/csp.rs` | `desktop_csp`: drops the base `connect-src` and appends `connect-src 'self' http://127.0.0.1:<port>`, plus `http://localhost:5173 ws://localhost:5173` in debug. The `allow(dead_code)` is gone. |
| `src-tauri/src/lib.rs` | `run()` binds `127.0.0.1:0` first, then sets `context.config_mut().app.security.csp = Csp::Policy(desktop_csp(base, port, cfg!(debug_assertions)))`, with `base` read from the configured CSP. The listener moves into `start` through the `setup` closure. `start` calls `raise_open_file_limit()` right after `init_logging` and serves with `serve(..., HEADER_READ_TIMEOUT, pending())`. |
| `src-tauri/src/self_test.rs` | After `GET /api/projects`, the script fetches `http://127.0.0.1:<port-1, or port+1 if that is 0>` and waits up to 3 s for a `securitypolicyviolation` with `effectiveDirective === 'connect-src'` and `blockedURI` on that origin. If none arrives, it throws, so the final POST never happens and the self-test exits 1. |

## Deviations from the tests report's notes (for the ledger)

1. **Deviation: hyper's `http1::Builder`, not hyper-util's `auto::Builder`.** `auto`'s `serve_connection_with_upgrades` first reads the version prefix (`ReadVersion`, `auto/mod.rs:279`). That read has no timer, so a socket that sends nothing would never reach the http1 header timer, and SEC-8 would stay open. `http1_only()` is ignored by `_with_upgrades` (its doc says so). Plain `serve_connection` with `http1_only` would work, but `server-auto` also turns on hyper's `http2`, which axum doesn't compile today. Nothing uses upgrades: no WebSocket routes, and axum here is HTTP/1 only. The ceiling is noted in a `ponytail:` comment.
2. **Deviation: the rlimit raise runs in `start()`, right after `init_logging`, not at the very start of `run()`.** Before that point no tracing subscriber exists, so the required warning would be lost. It still runs before `AppState::load` opens any DuckDB files. The one socket bound earlier in `run()` doesn't matter, because the limit is process-wide.
3. **Default: dev-server shutdown.** On ctrl-c the accept loop returns and `main` exits. In-flight connections are dropped with the runtime and not drained. axum's graceful drain was not kept, because it's a dev tool.
4. **Default: hyper's http1 header timer also restarts before each later request on a keep-alive connection.** So a kept-alive connection that stays idle for 10 s is closed too. That is harmless: clients reconnect.

## Gate

- `docs/loop/gate.sh quick http::serve::tests csp::tests`: **GATE PASSED** (fmt, clippy `-D warnings`, 5 + 4 tests).
- `cargo test -p quark --locked`: 16 passed.
- `cargo test -p quark-core --locked` (full): all pass, 517 lib tests plus the integration and bin suites, with 0 failed (17 ignored, as before).

## Self-test (SEC-4), checked locally in debug

Ran `npm run dev` with `QUARK_SELF_TEST=1 QUARK_DATA_DIR=<scratch> target/debug/quark`:
- With the new CSP step: **exit 1**.
- Rebuilt once with only the CSP step removed (then restored): **exit 0**.

So the debug run can't pass the check, as the tests report predicted. The window loads `devUrl` from Vite, where Tauri applies no CSP, so the stray fetch is refused at TCP level and no violation fires. The exit 0 run also shows the new `serve` working end to end in the real app: the authenticated GET, the blob download and the POST all succeeded.

**Not done: the bundled check.** `tauri build --debug --bundles app` then running the bundled binary is the real proof that the CSP step passes. It costs disk (L37, L43), and the tests report says it needs the orchestrator's go-ahead, so I didn't run it. CI's bundle job runs it otherwise. Without that run, a passing bundled self-test is unverified. Two things could fail there: WebKit could report `blockedURI` in an unexpected form, or the bundled page could not be served under the runtime-set CSP.

## For review

- That the rlimit raise is actually attempted has no test (see the tests report's seam note). Check `lib.rs` `start` and `quark-dev-server.rs` `main` by eye.
- If the configured CSP is ever absent, `desktop_csp("")` yields only the `connect-src` directive. That is stricter than having no CSP at all.
