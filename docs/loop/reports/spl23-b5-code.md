# SPL-23 batch 5 code (SEC-7, SEC-9)

All 4 red tests green, none weakened. `cargo test -p quark-core --locked`: 532 lib tests + others pass. Quick gate passed. `tests/test_dev_servers.py`: 2 passed. Nothing committed.

## SEC-7
`http/mod.rs`: `request failed` now logs path, status and `class` (leading label before the first `:`, plain words only, <=40 chars, else `other`). Detail never logged. Response unchanged.
Note: a real `Invalid SQL query: Conversion Error: ...` logs class `Invalid SQL query`. A fixed phrase like `Dataset not found` stays (existing guard `requests_are_logged_without_secrets` needs it).

Other `tracing` calls reviewed. None log cell values. Paths logged (home-folder disclosure, same class as SEC-7), left alone as out of scope:
- `runtime/files.rs:33,54`, `runtime/dirs.rs:79`, `runtime/state.rs:57` (`path`/`folder` of cache and upload files)
- `src-tauri/src/downloads.rs:43,101,106` (download destination), `:49` logs a `url`
- `%error` on io/DuckDB errors (`exports/*`, `uploads.rs:105`, `columnar.rs:172`, `catalog.rs:102`, `state.rs:42`, etc.) can embed a path or, for DuckDB errors, a value. Not fixed: needs a policy call.

## SEC-9
- `frontend/vite.config.ts`: dropped `host: '0.0.0.0'` and `allowedHosts` (loopback default). Proxy kept.
- `frontend/package.json`: added `dev:tunnel` = `vite --host`. No frontend README exists, so no doc. Tunnel hosts also need `allowedHosts` added by hand.
- `quark-dev-server.rs`: `dev_app(state, port)` adds a Host layer: 403 unless Host is exactly `127.0.0.1:<port>` or `localhost:<port>`. `main` already passed the bound port.
- Host check on pytest and harness: they use `127.0.0.1:<port>` URLs (grep of `tests/*.py` and `gate.sh` found no other hosts); gate and pytest pass.

## Files changed (mine)
- crates/quark-core/src/http/mod.rs
- crates/quark-core/src/bin/quark-dev-server.rs
- frontend/vite.config.ts
- frontend/package.json
- docs/loop/reports/spl23-b5-code.md

`git status --short` also shows the test worker's files (tests.rs x2, tests/test_dev_servers.py, briefs, reports, ledger, workers-log).
