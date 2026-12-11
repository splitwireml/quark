# SPL-23 batch 5 review (SEC-7, SEC-9)

**Verdict: ship.** No P0 or P1. Four P2s and one nit, none blocking.

Scope: the uncommitted diff outside `docs/loop`: `http/mod.rs`, `http/tests.rs`, `quark-dev-server.rs`, `quark-dev-server/tests.rs`, `frontend/vite.config.ts`, `frontend/package.json`, and `tests/test_dev_servers.py`.

## Gate
`docs/loop/gate.sh full`: **GATE PASSED** (exit 0).
- fmt and clippy were clean.
- Core: 532 lib tests plus integration tests, all ok.
- Tauri: 15 ok.
- pytest against Rust: 162 passed, 20 skipped.
- pytest against Python: 178 passed, 4 skipped.
- Frontend: test, check and build passed.
- Live: `ok no_failed_requests`.

## SEC-7: live probes (debug `quark-dev-server`, port 0, scratch data dir)
I uploaded `people_secret.csv` with the cell `123-45-6789`, then ran these requests:

| Request | Response detail (unchanged, full) | Log line |
|--|--|--|
| SQL with literal `'ZZTOPSECRET'` and a bad column | `Invalid SQL query: Binder Error: …` | `class="Invalid SQL query"` |
| `CAST(ssn AS INTEGER)` | `Invalid SQL query: Conversion Error: Could not convert string '123-45-6789'…` | `class="Invalid SQL query"` |
| Attach `/Users/alice/hidden/secretdb.duckdb` | `Database not found` | `class="Database not found"` |
| Metric formula `sum(CAST(ssn AS INT))` and `max('FORMULASECRET'::INT)` | `This metric formula did not run: Conversion Error: …` | `class="This metric formula did not run"` |
| Bad JSON body | `Failed to deserialize…` | `class="other"` |

I grepped the whole stderr log for `123-45-6789|ZZTOPSECRET|FORMULASECRET|secretdb|/Users/alice|people_secret|scratchpad`: **0 hits**. Every line keeps the route, the status and a class, so errors stay diagnosable by route and status. The class is coarse, though (P2-1).

I read every other `tracing!` and `eprintln!` call in `crates/` and `src-tauri/src`:
- None logs SQL text.
- `columnar.rs:172` logs only the outermost anyhow context, by design.
- Paths are logged at `runtime/files.rs:33,54`, `runtime/dirs.rs:79`, `runtime/state.rs:57` and `src-tauri/src/downloads.rs:43,101,106`.
- `%error` on io and DuckDB errors (exports, `uploads.rs:105`, `catalog.rs:102`, `state.rs:42`) can carry a path.

The code report already lists these (P2-3).

## SEC-9: live probes
**Dev server Host check** (raw sockets, port P):

| Host | Status |
|--|--|
| `127.0.0.1:P` | 200 |
| `localhost:P` | 200 |
| none (HTTP/1.1 or HTTP/1.0) | 403 |
| `127.0.0.1:P.evil` | 403 |
| `[::1]:P` | 403 |
| `LOCALHOST:P` and `Localhost:P` | 403 |
| `127.0.0.1:P+1` | 403 |
| bare `127.0.0.1` or `localhost` | 403 |
| `localhost.:P` | 403 |
| `127.0.0.1:0P` | 403 |
| `evil.example:P` | 403 |

The case variants failing closed is fine, because browsers lowercase the Host. The server binds only `127.0.0.1`, so the `[::1]` 403 cannot block anything legitimate.

**Vite, `npm run dev`:**
- Listens on `127.0.0.1:5173` only (`lsof`) and prints "Network: use --host to expose".
- `localhost:5173/api/projects` returns 200 through the proxy, which rewrites Host to `127.0.0.1:8000`, so it passes the dev-server check.
- Vite answers `Host: evil.example:5173` with 403.
- Tauri's `devUrl` is `http://localhost:5173`, which still resolves.

**`npm run dev:tunnel`:** binds `*:5173` (LAN), which is the opt-in. A `*.trycloudflare.com` Host gets 403 (P2-2).

**Workflow:** the live harness (it uses `127.0.0.1:<port>` and the proxy) and pytest against Rust both passed in the gate.

## Findings

### P2-1. The logged class is too coarse for SQL and formula errors
`error_class` (`http/mod.rs:77`) takes only the first `:` segment. Real details are wrapped in a prefix: `Invalid SQL query: Conversion Error: …` (`relation/target.rs:44`, `pages/service.rs:68`, `exports/service.rs:73`), `This metric formula did not run: …` and `Invalid filter value: …`. So Parser, Binder, Catalog and Conversion errors all log as `Invalid SQL query`. The threat model's patch names `Conversion Error` as the example class. The new test uses an unprefixed `Conversion Error: …` detail, a shape real requests never produce, so it passes without covering this.

**Failure scenario:** a user reports "queries fail" and attaches logs. Every line reads `class="Invalid SQL query"`, so support can't tell a typo (Parser) from a type problem (Conversion) or a missing table (Catalog).

**Fix:** when the second segment is plain words ending in ` Error` (DuckDB's class names), append it: `Invalid SQL query: Conversion Error`. Restrict this to the ` Error` suffix so that an anyhow chain (`Could not open source: <name>`) can't leak a plain-word file name. Change the test detail to the real prefixed shape.

### P2-2. `dev:tunnel` doesn't work for tunnels, and it exposes the tokenless API to the LAN
`package.json` `dev:tunnel` is `vite --host`. Without `allowedHosts`, Vite answers a `*.trycloudflare.com` Host with 403 (confirmed), so the script named "tunnel" serves no tunnel. What it does do is bind `0.0.0.0`, where `Host: 192.168.x.x:5173` → `/api/projects` returns 200 through the proxy. That's the opt-in, but the name hides the LAN exposure.

**Failure scenario:** a developer runs `npm run dev:tunnel` on café Wi-Fi expecting a Cloudflare tunnel. The tunnel returns 403, and the API is open to the LAN anyway.

**Fix:** rename it to `dev:lan`, or drop the script and document `npm run dev -- --host` (the threat model's wording). For a real tunnel, document `__VITE_ADDITIONAL_SERVER_ALLOWED_HOSTS=.trycloudflare.com`.

### P2-3. Residual path disclosure in other logs (out of scope, pre-existing)
- Home-folder paths: `runtime/files.rs:33,54`, `dirs.rs:79`, `state.rs:57`, `downloads.rs:43,101,106`, and `%error` on io errors.
- The request `path` logs dataset IDs, which are base64 of `["main","<table>"]`. The table name comes from the file name: the probe logged `WyJtYWluIiwicGVvcGxlX3NlY3JldCJd`, which decodes to `people_secret`.

This is the same disclosure class as SEC-7, at a lower sensitivity (names, not cell values).

**Failure scenario:** a user attaches logs to a support request, and the logs carry `/Users/<name>/Library/…` and decodable source file names.

**Fix:** a ledger ruling, then a follow-up issue. Not this batch.

### P2-4. The Vite pytest checks are literal strings only
`test_dev_servers.py` checks only for the absence of `0.0.0.0` and `trycloudflare`, so `host: true` or `host: '::'` would pass while exposing the LAN.

**Failure scenario:** a later edit adds `host: true`, and the test stays green.

**Fix (cheap):** also assert that there is no `host:` key under `server`, for example with the regex `\bhost\s*:`.

### Nit. Duplicate Host headers: the first one wins
`Host: 127.0.0.1:P` followed by `Host: evil` returns 200, and the reverse order returns 403. Browsers can't send two Host headers, and the server is loopback-only, so this isn't exploitable through DNS rebinding. No action needed.

## Other notes
- The `dev_app` middleware reads the header once and has no allocation per request beyond the two `format!` calls at build time. Clean.
- `main` passes `address.port()`, the port actually bound, so `--port 0` works (the harness relies on this).
- There are no other new behaviours in the diff.
