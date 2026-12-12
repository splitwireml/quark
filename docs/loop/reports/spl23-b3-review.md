# SPL-23 batch 3 (shell start-up): review

Worker: spl23-b3-review. Read-only, nothing committed. Scope: the uncommitted diff (SEC-4, SEC-8).

**Verdict: `fix`.** There is one P1: the debug self-test now always fails. Everything else is P2 and can ship.

## Gate

- `docs/loop/gate.sh quick http::serve::tests csp::tests`: **GATE PASSED**. fmt, clippy and the build pass, and 5 + 4 tests pass.
- `cargo test -p quark --locked`: 16 passed, 0 failed.

## Findings

### P1-1. The debug self-test can no longer pass, so the local check SPL-19 relies on is broken

**Where.** `src-tauri/src/self_test.rs`, `SCRIPT`: the CSP step always runs.

**Failure scenario.** A developer runs `npm run dev` and `QUARK_SELF_TEST=1 target/debug/quark`, which is the local self-test the code worker also used.
- The window loads `devUrl`. Tauri adds its CSP header only to assets served through its own protocol (`tauri-2.12.1/src/manager/mod.rs` `get_asset`, `:427-440`). `devUrl` pages never pass through there.
- So the stray fetch is refused at the TCP level, and no `securitypolicyviolation` fires.
- The script throws after 3 s, and the run exits 1 every time. The code worker saw exactly this: exit 1 with the step, exit 0 without it.

So the step can't tell a broken CSP from a dev build, and the local self-test is useless.

**Fix (recommended).** Include the CSP step only when `!tauri::is_dev()`.
- `is_dev()` is `!cfg!(feature = "custom-protocol")` (`tauri-2.12.1/src/lib.rs:317`). Tauri uses the same switch to decide between loading `devUrl` and serving through its own protocol with the CSP (`manager/mod.rs:347-353`).
- So the step runs exactly when a CSP is enforced. That includes every `tauri build` bundle, release or `--debug`, and therefore CI's bundle job (L57).
- It can't be skipped by mistake in a bundle, because the bundle build enables `custom-protocol`.
- Build `SCRIPT` from two parts, for example a `CSP_STEP` const spliced in with `if tauri::is_dev() { "" } else { CSP_STEP }`.
- Don't key this on `cfg!(debug_assertions)`. A `tauri build --debug` bundle has a CSP and must run the step.
- An in-page check of `location.protocol` would also work, but it is a weaker proxy: Windows serves the app over `http://tauri.localhost`.

**Vacuity check (passes).** With the step included, the check can't pass vacuously:
- With no CSP, or with the old `127.0.0.1:*`, no violation fires, and the timer rejects the promise.
- The listener is registered before the fetch.
- It accepts only `effectiveDirective === 'connect-src'` with `blockedURI` on the other port. Violations from Tauri's own IPC fetches (`ipc:`, `http://ipc.localhost`, which are not in `connect-src`) can't satisfy it.
- Nit, optional: `blockedURI.startsWith('http://127.0.0.1:5432')` would also match port `54321`. That can't cause a false pass, because the API port is allowed and raises no violation. `new URL(event.blockedURI).port === String(otherPort)` is exact.

### P2-1. The debug Vite allowance has no effect in `tauri dev`, and in a debug bundle it widens reach to the tokenless dev API

**Where.** `src-tauri/src/csp.rs`, `is_debug` branch, which `lib.rs` sets from `cfg!(debug_assertions)`.

**Failure scenario.**
- Under `cargo tauri dev`, or a plain debug `cargo run`, no CSP is sent at all (see P1-1), so `localhost:5173` in the policy changes nothing.
- The allowance only takes effect in a `tauri build --debug` bundle. That page is served from `tauri://localhost` and never needs Vite.
- In that bundle, injected script can fetch `http://localhost:5173/api/...`. Vite proxies that to `127.0.0.1:8000`, which is `quark-dev-server` with no token (SEC-9), if the developer happens to run it.
- This affects debug bundles only, so it's low impact.

**Fix.** Either drop the Vite entries, or key them on `tauri::is_dev()`, where they are dead anyway. Either way, `debug_policy_also_allows_the_vite_dev_origin` changes with it; it's a test-spec call for the orchestrator. Shipping as is is acceptable.

### P2-2. Residual SEC-8: a flood that keeps reconnecting still freezes the API when the raise is impossible

**Measured** (dev server, 300 idle sockets, stdlib Python):

| Limits | During the flood | After 12-17 s | Accept errors |
|---|---|---|---|
| Soft 256, hard unlimited (the GUI default) | `GET /api/projects` 200 in 0.00 s; log says `raised the open-file limit soft=256 target=10240` | 300/300 idle sockets closed by the server; GET 200 | 0 |
| Soft and hard both 256 (no raise possible) | GET timed out after 5 s | 256/300 closed (the other 44 were still queued in the backlog, waiting to be accepted); GET 200 | 10 |

The patch does what the threat model specifies.

**Residual.** An attacker that reopens its sockets every 10 s holds the descriptors indefinitely:
- It needs more than 10 240 sockets once the raise works.
- It needs only 256 if the hard limit is low.

There is no per-peer or global connection cap. Record this as a residual in the threat model, or take it to SPL-24. It doesn't block this batch.

### P2-3. Idle keep-alive connections now close after 10 s

hyper restarts the head timer before each request on a kept-alive connection. I confirmed this: a socket left idle for 15 s after its response got `EPIPE` on its next request.

**Risk.** If a request is sent on a pooled connection just as the server closes it, the request may fail.
- WebKit retries idempotent requests.
- A non-idempotent POST, such as an import, could rarely surface as a network error.
- `axum::serve` never closed idle connections before this change.

This was accepted as default 4 in the code report. It's low risk, so the only action is to note it. If it ever shows up in practice, hyper's head timeout can't be split from the idle timeout. The option then is a longer `HEADER_READ_TIMEOUT`.

### P2-4. The dev server no longer drains in-flight requests on ctrl-c

On SIGINT the accept loop returns and `main` exits. I verified that the process exits. In-flight requests are dropped with the runtime, where `axum::serve` used to drain them.

No harness depends on the drain:
- `tests/backend_client.py:68-73` terminates or kills the server.
- `crates/quark-core/tests/dev_server.rs:37` and `frontend/tests/live/harness.mjs:28` kill it.

The Tauri shell passes `pending()`, as it effectively did before. This is a dev tool and an accepted default, so no action.

### P2-5 (nit). The macOS `os_cap` is hard-coded to 10 240

If an admin lowered `kern.maxfilesperproc` below 10 240, `setrlimit` would fail with `EINVAL`. The code logs a warning and doesn't raise the limit at all. On this Mac the value is 61 440, and the macOS default is well above 10 240. No action unless that comes up; a fallback would retry with `kern.maxfilesperproc`.

## Checked and fine

**CSP takes effect in a bundle.**
- tauri-codegen injects no `<meta>` CSP. It only adds nonce tokens and script hashes (`tauri-codegen-2.7.1/src/context.rs:71-90`).
- At request time, `get_asset` builds the header from `manager.config()`, through `csp()`, `set_csp` and `Csp::DirectiveMap`.
- `config_mut()` runs on `context` before `Builder::build(context)`, so the runtime policy is the one the webview gets.
- `dev_csp` is not set, so it can't override the policy.

**No directive is lost.**
- `desktop_csp` keeps every other directive verbatim and moves `connect-src` to the end. `policy_keeps_every_other_configured_directive` checks both modes against the real `tauri.conf.json`.
- `ipc:` and `http://ipc.localhost` were already missing from the base `connect-src`, and Tauri falls back to `postMessage` for IPC. So this is not a regression.

**`[::1]` and `localhost`.**
- The API binds `127.0.0.1` only, and the page's `base` is `http://127.0.0.1:<port>` (`lib.rs:135`).
- CSP host-sources match the host literally. In a release build, `localhost:*` and `[::1]:*` are blocked, and so is every other `127.0.0.1` port.

**The early bind in `run()`.** It panics through `expect`. Before, the bind failed through `setup` and `build().expect`, so the outcome is the same. The listener moves into `start` unchanged, and `set_nonblocking` still runs.

**Serve: long requests are not cut off** (dev server, real sockets):
- A 15-byte JSON body sent one byte at a time over 21 s gave `201 Created`. The timer stops once the head is parsed (`hyper-1.11.1/src/proto/h1/conn.rs:270-277`).
- For a 23.5 MB, 400 000-row CSV export, the client stalled for 15 s before reading, with `SO_RCVBUF` at 4 KiB. The response was `200` with all 400 001 lines.
- hyper only reads a new head when `reading` is `Init`, so no head timer runs while a request is in flight or a response is being written (`conn.rs:175-185`).

**Serve: HTTP/1 only is safe.** There are no `ConnectInfo` extractors, WebSocket routes or upgrades in `crates/` or `src-tauri/src`.

**The dev server uses the same `serve`.** It also uses `HEADER_READ_TIMEOUT` and calls `raise_open_file_limit()` after tracing is set up.

**The rlimit raise.**
- It runs on unix only. Windows compiles it out.
- An infinite limit (`None`) is read as `u64::MAX`, and an infinite soft limit means no raise. There is no `unwrap` or panic path.
- A `setrlimit` failure only logs a warning.
- In the Tauri shell it runs after `init_logging`, so the warning reaches the log file, and before `AppState::load` opens any DuckDB files.
- That it is actually attempted at start-up shows in the log line above, from the dev server. The shell has the same call in `start`.
