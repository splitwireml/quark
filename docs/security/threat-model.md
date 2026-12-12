# Quark desktop threat model

SPL-23, step 0: analysis, no signing. Branch `rust-desktop/macos-backlog` at `bd25cbe`, 2026-12-11, worker `spl23-analysis`.

Rulings L19 and L32 apply. Signing, notarization and Authenticode wait for credentials. Hardened runtime and entitlements go to SPL-27. SPL-19 has already closed the downloads item.

**Scope.** The macOS desktop app: the Tauri shell (`src-tauri`), the engine (`crates/quark-core`) and the Svelte UI (`frontend`). Also the CI pipeline (`.github/workflows/ci.yml`) and the developer servers that serve the same API (`quark-dev-server`, Vite, the legacy Python backend). Linux is parked (L7). Windows appears only where the code is shared.

**Method.** Code reading, dependency audits, and live probes against the real router. The `quark-dev-server` binary built from this commit serves the same `router()` as the app, without the token layer; the token layer has its own tests. Scratch files stayed outside the repo. Nothing in the repo changed except this file and the loop report.

## 1. How the app is put together

```
WKWebView (tauri://localhost)               Tauri shell (src-tauri/src/lib.rs)
 Svelte SPA, CSP from tauri.conf.json  <--  binds 127.0.0.1:0, makes a 256-bit token,
 window.__QUARK_API__ = {base, token}       injects it with a main-frame init script,
        |  fetch + Bearer token             guards navigation and downloads
        v
127.0.0.1:<random port>: axum router (quark-core) inside secure(): CORS -> Host -> token
        |
        |  SQL route: exactly one SELECT (json_serialize_sql), run through query(?)
        v
DuckDB engines, each locked down after setup (enable_external_access = false)
  node (one source)    workspace (project)   join     export writer   cache imports
  allows: parent dir   allows: exact files   exact    export dir      (no user SQL)
        |
        v
data/uploads/<uuid>.<ext>, attached .duckdb/.db files in place, cache/columnar,
cache/duckdb-tmp (spill), cache/exports, logs (3 daily files), ~/Downloads
```

## 2. Assets

| ID | Asset | Where it lives |
|--|--|--|
| A1 | User data: uploaded copies, attached databases, caches, spill files, exports | App data and cache folders; attached files stay where they are |
| A2 | The API token | Quark's memory and the page's `window.__QUARK_API__` |
| A3 | Everything else the user can read: home folder, keys, documents | Local disk |
| A4 | Integrity of attached databases, which open read-only | The user's folders |
| A5 | Availability of the app and the Mac: memory, disk, file descriptors | |
| A6 | Release artifacts and the build pipeline, including the repository token | GitHub Actions |
| A7 | Developer machines running the dev servers | |

## 3. Actors

| ID | Actor | Can | Cannot |
|--|--|--|--|
| T1 | A malicious file the user opens: CSV, TSV, JSON, Parquet, XLSX or DuckDB | Feed crafted bytes to DuckDB and calamine; choose file, sheet and column names | Run SQL of its choosing: nothing stored in a file runs on open |
| T2 | A malicious web page in the user's browser | Send requests to loopback ports; rebind DNS | Read the token; read responses without CORS |
| T3 | Another local process or account on the Mac | Connect to the loopback port; read world-readable files | Read `~/Library` (mode 0700); guess a 256-bit token |
| T4 | A compromised dependency or build tool: crates, npm, Actions, the Tauri CLI | Run code at build time or inside the app | |
| T5 | Someone on the same network as a developer | Reach servers bound to `0.0.0.0` | Reach the shipped app, which binds loopback only |

Malware running as the same user with that user's full rights is out of scope: it can already read everything the app can.

## 4. Trust boundaries

| ID | Boundary | Control today |
|--|--|--|
| B1 | Page to API | Bearer token, Host check, CORS allow-list (`crates/quark-core/src/http/secure.rs:72-113`) |
| B2 | Other processes and browser pages to the loopback port | The same, plus the loopback bind (`src-tauri/src/lib.rs:55`) |
| B3 | API to DuckDB | One SELECT (`relation/guard.rs:12-44`), run as `query(?)` (`relation/target.rs:91-94`), lockdown per engine (`runtime/dirs.rs:62-83`) |
| B4 | File bytes to parsers | DuckDB readers and calamine, inside the app process, with no sandbox |
| B5 | Page to native code | No capabilities (`src-tauri/gen/schemas/capabilities.json` is `{}`), navigation guard (`src-tauri/src/lib.rs:127`), download handler (SPL-19) |
| B6 | Source to release artifact | GitHub Actions, npm, crates.io, PyPI, the Tauri CLI |
| B7 | Developer machine to the network | Vite's and the dev server's bind addresses |

## 5. What holds

These were checked and need no change.

| Control | Evidence |
|--|--|
| The token is 32 bytes from the OS (`getrandom`), written as 64 hex characters. There is one per process, it lives only in memory, and it is never logged. | `http/secure.rs:36-44`; tests `token_is_64_hex_and_unique` and `debug_output_redacts_the_token`; all 41 `tracing` calls in shipped code read, none prints it |
| Only the main frame receives the token | `WebviewWindowBuilder::initialization_script` runs in the main frame only in tauri 2.12.1; `initialization_script_for_all_frames` is the variant for subframes |
| The exact Host check `127.0.0.1:<port>` blocks DNS rebinding. A wrong token gets 401. A foreign origin gets no CORS headers. | `http/secure.rs:85-113`; `cargo test -p quark-core --locked --lib http::secure`: 13 passed |
| Browser pages can't use the API | They don't have the token and can't read it through CORS; a rebound name fails the Host check |
| The SQL route accepts only one SELECT | Probes on a CSV node, a DuckDB node and a project workspace: `ATTACH`, `SELECT * FROM query('ATTACH ...')`, `INSTALL httpfs`, `LOAD httpfs`, `COPY (SELECT 1) TO ...`, `SET enable_external_access = true`, `SET allowed_directories = ['/']`, `PRAGMA enable_profiling`, `CALL pragma_version()`, `EXPLAIN ANALYZE SELECT 1` and `SELECT 1; SELECT 2` each got 422 "SQL accepts only one read-only SELECT query" |
| The lockdown stops reads outside the allow-list | On the same three engines, each of these got 422 `Permission Error ... file system operations are disabled by configuration`: `read_csv` and `read_text` of a file outside, `glob('<outside>/*')`, `glob('/*')`, a replacement scan `FROM '<outside>/secret.csv'`, `read_text('/etc/passwd')`, `read_text('<uploads>/../registry.json')`, `read_text('<uploads>/<id>.csv/../../projects.json')` and `read_csv('https://example.com/x.csv')` |
| The lockdown can't be undone, even below the guard | `runtime/dirs/tests.rs:83` (`lockdown_cannot_be_undone`); DuckDB 1.5.4 answers `SET enable_external_access = true` with "Cannot enable external access while database is running" |
| No extension loads after lockdown, and a crafted database doesn't fetch one when it opens | `duckdb_extensions()` gets a Permission Error on `~/.duckdb/extensions`. A `.duckdb` whose table uses the `inet` extension's type was attached by a server running with an empty `HOME`. It opened and was queried, and no extension was downloaded. |
| A malicious DuckDB file can't read other files through its views | Views over `read_text('<outside>/secret.txt')` and `read_csv('/etc/passwd')` both returned a Permission Error |
| Path tricks in upload names do nothing | `../../../../outside/evil.csv`, `..\\..\\evil.csv`, `/etc/passwd.csv` and `nul.csv/../../a.csv` were each saved as `data/uploads/<uuid>.csv` (`features/sources/uploads.rs:41-44`). A name containing `'";DROP TABLE t;--` became the view `x_22_drop_table_t_q`. |
| Exports can't carry live formulas | CSV export neutralizes them (`features/exports/tests.rs:138`); XLSX cells are written as strings (`features/exports/xlsx.rs:126,134`) |
| The Tauri IPC surface is empty | No `capabilities/` folder and no plugins; `withGlobalTauri` unset; the `devtools` feature is off in release; `window.open` has no handler, so wry opens nothing |
| No credentials are stored | No keychain use, secrets or keys in the code; `CREATE SECRET` is not a SELECT |
| A crash can't corrupt the catalog | `runtime/registry.rs:46-85` writes a temporary file, then renames it |

## 6. Findings

**Severity.**
- **P0**: a realistic actor can exploit it now against a shipped build, causing data loss, disclosure or code execution. None found.
- **P1**: a realistic path into the release pipeline, or a crash or compromise from one opened file. Fix before the first distributed build.
- **P2**: defense in depth, narrow preconditions, dev-only, or hygiene.

**Track.** "Now" means a patch needs no credentials. "SPL-27" means packaging. "Deferred" means it waits for credentials (L19).

| ID | Sev | Title | Actor | Track |
|--|--|--|--|--|
| SEC-1 | P1 | The bundle job runs an unpinned Tauri CLI fetched at build time | T4 | Now |
| SEC-2 | P1 | Actions are pinned by mutable tags, and the workflow sets no `permissions:` | T4 | Now |
| SEC-3 | P1 | A 257 KB crafted XLSX makes Quark use 827 MB before any sheet is read | T1 | Now |
| SEC-4 | P2 | The CSP lets page script reach every loopback port | T4, through the page | Now |
| SEC-5 | P2 | Flat-file and workbook nodes can read every upload and every spill file | T1, pasted SQL | Now |
| SEC-6 | P2 | DuckDB runs with its configuration unlocked, extension auto-install on and no spill cap | Defense in depth | Now |
| SEC-7 | P2 | Failure logs keep cell values and absolute paths for three days | Disclosure | Now |
| SEC-8 | P2 | Idle loopback connections from any local process freeze the API | T3 | Now |
| SEC-9 | P2 | The dev servers expose a tokenless API to the LAN and to DNS rebinding | T2, T5 | Now |
| SEC-10 | P2 | The lockfiles carry known advisories, none reachable as used | T1, T4 | Now |
| SEC-11 | P2 | CI has no audit or SBOM, and the prod-only npm audit skips the shipped Svelte runtime | T4 | Now |
| SEC-12 | P2 | Some versions float outside the lockfiles | T4 | Now |
| SEC-13 | P2 | Untrusted files are parsed in-process, and DuckDB treats data files as trusted | T1 | SPL-27 |
| SEC-14 | P1 | macOS builds are unsigned and not notarized | T4 | Deferred |
| SEC-15 | P1 | The Windows installers and binary are unsigned | T4 | Deferred |
| SEC-16 | P2 | Hardened runtime and entitlements are neither configured nor checked | T3, T4 | SPL-27, needs signing |
| SEC-17 | P2 | There is no update channel for security fixes | All | SPL-27; the key is deferred |

### SEC-1: P1. The bundle job runs an unpinned Tauri CLI fetched at build time

**Where.** `.github/workflows/ci.yml:102`: `npx --yes @tauri-apps/cli@^2.12 build ${{ matrix.args }}`.

**Failure scenario.** A malicious or broken `@tauri-apps/cli` 2.x is published to npm. So could one of its per-platform binary packages. On the next push to `main` or manual run, `npx --yes` installs it without asking and runs it with the job's token. It then writes the DMG, MSI, EXE and DEB that the job uploads as the `quark-*` artifacts. Review can't catch this: the CLI is in no lockfile, so its version, integrity hash and dependency tree change between builds without any diff.

**Evidence.** `grep -c '@tauri-apps/cli' frontend/package-lock.json` gives `0`. The Rust side pins `tauri = "2.12"`, resolved to 2.12.1 in `Cargo.lock`. The bundler that packages the app, and later signs it, is whatever npm serves that day.

**Patch.** Add `@tauri-apps/cli` to `frontend/package.json` devDependencies at an exact version that matches the `tauri` crate's minor, so `package-lock.json` pins it with an integrity hash. The bundle job then runs the binary that `npm ci` installed, never `npx --yes`. It also prints `tauri --version` so the log shows the pinned version.

**Test that fails today.** Add `tests/test_ci_supply_chain.py`, a plain-text pytest with no YAML library, over `.github/workflows/*.yml` and `frontend/package-lock.json`. It fails on any `npx --yes` or `npx -y`, and on a lockfile with no `node_modules/@tauri-apps/cli` entry carrying an `integrity` field. Today both checks fail: line 102 and the lockfile.

### SEC-2: P1. Actions are pinned by mutable tags, and the workflow sets no `permissions:`

**Where.** `.github/workflows/ci.yml:21,27,34,42,53,81,91,98,110,119,120,132,133,147,148,155` use `@v4`, `@v2` or `@v5`. No `permissions:` key appears anywhere in the file.

**Failure scenario.** Someone moves a tag such as `Swatinem/rust-cache@v2` or `astral-sh/setup-uv@v5` to a malicious commit, as happened to `tj-actions/changed-files` in March 2025. The bundle job runs `rust-cache` before `tauri build`, so it can change the cargo registry cache, `target/` or the toolchain, and the released binaries carry its code. With no `permissions:` block, the job's `GITHUB_TOKEN` gets the repository's default, which can be read-write. Read-write is enough to push a branch or a tag.

**Evidence.** `grep -n 'uses:'` lists 16 tag-pinned uses. Five of them are third-party: `Swatinem/rust-cache` three times and `astral-sh/setup-uv` twice. `grep -c 'permissions:'` gives 0. I didn't read the repository's default token setting, because workers don't touch the remote.

**Patch.** Add a top-level `permissions: contents: read`. Pin every `uses:` to a full commit SHA, with the version in a comment (`actions/checkout@<40-hex> # v4.x.y`). Add `.github/dependabot.yml` with `package-ecosystem: github-actions` to propose pin bumps.

**Test that fails today.** The same pytest requires every `uses:` to end in `@` plus 40 hex characters, and requires a top-level `permissions:` key. Today it finds 16 tag refs and no block.

### SEC-3: P1. A 257 KB crafted XLSX makes Quark use 827 MB before any sheet is read

**Where.** `crates/quark-core/src/runtime/cache/workbook.rs:182-185`: `open` calls `Xlsx::new`. In calamine 0.36.1 that reads the whole shared-string table into a `Vec<String>` (`src/xlsx/mod.rs:2562`). An upload reaches it through `stage_workbook` (`runtime/catalog.rs:111-120`), which calls `sheet_names` (`workbook.rs:89-95`). Each sheet's import reaches it again through `stage_sheet` (`workbook.rs:98-107`).

**Failure scenario.** A user drops a 3 MB `report.xlsx` from an email into Quark. Its `xl/sharedStrings.xml` inflates to about 3 GB, since deflate reaches roughly 1000:1 on repeated text. While staging the upload, before the sheet picker appears, Quark allocates several times that. macOS kills the process, or the Mac starts swapping. Every retry and every sheet import repeats it.

**Evidence.** A scratch Python script wrote a valid one-sheet workbook. Its first shared string is 256 MiB of `A`. The sheet's two cells point at a second, short string, so the data never needs the big one. The file is 262,733 bytes on disk. Each file was uploaded to `quark-dev-server` running under `/usr/bin/time -l`:

| File | Size | Upload | Peak RSS |
|--|--|--|--|
| Control `small.xlsx` | 1,798 B | 201 in 0.02 s | 18,481,152 B |
| Crafted `bomb.xlsx` | 262,733 B | 201 in 3.2 s | 826,703,872 B |

That's about 3.2 bytes of memory per inflated byte, about 3,100 times the file's size.

**Patch.** Check the workbook before calamine sees it. Open the file with the `zip` crate, which is already in the tree through calamine. calamine loads every part except `xl/worksheets/*` whole, so stream each of those parts through a reader that counts inflated bytes against a fixed budget, for example 256 MiB for shared strings and 1 GiB in total. Over budget, answer 422 "Workbook is too large to open". Count the bytes actually inflated: a crafted file can understate the sizes in the zip's central directory. Then bump calamine (SEC-10).

**Test that fails today.** In `runtime/cache/workbook/tests.rs`, build a workbook with `zip::ZipWriter` whose shared-string part inflates past a small test budget, and assert that the workbook check fails. Today `sheet_names` returns `Ok(["Sheet1"])` for it. Add a route test: uploading that workbook must answer 422. Today it answers 201.

### SEC-4: P2. The CSP lets page script reach every loopback port

**Where.** `src-tauri/tauri.conf.json:15` sets `connect-src 'self' http://127.0.0.1:*`. The real port is known only after `TcpListener::bind` at `src-tauri/src/lib.rs:55-57`.

**Failure scenario.** A script gets into the page, through a future `{@html}` mistake or a compromised npm package in the bundle. It can then call the user's other loopback services: a running `quark-dev-server` on :8000, which has no token, Jupyter, a local LLM server, Docker's TCP API, or a local proxy that forwards to the internet. With the port pinned, it could reach only Quark's own API. The token already gives such a script Quark's data, so the gain is cutting its reach beyond Quark. The triage names this item: "the open CSP port gets narrowed".

**Evidence.** Tauri reads the CSP from the runtime config (`tauri-2.12.1/src/manager/mod.rs:361-372`) and merges in the asset hashes on each response (`:427`). `Context::config_mut()` exists (`tauri-2.12.1/src/lib.rs:438`), so the policy can be set at start-up, once the port is bound.

**Patch.** In `run()`, bind the listener before building the app and pass it to `start`. Set `context.config_mut().app.security.csp` to the policy from `tauri.conf.json`, with `connect-src 'self' http://127.0.0.1:<port>`. Debug builds keep `'self'` for the Vite origin.

**Test that fails today.** Add a unit test on the pure function that builds the policy: it must name the bound port and contain no `:*`. In the bundle self-test script (`src-tauri/src/self_test.rs:19-38`), a `fetch` to a different loopback port must raise `securitypolicyviolation` before the self-test can pass. Today the CSP allows that fetch, so no violation fires and the check fails.

### SEC-5: P2. Flat-file and workbook nodes can read every upload and every spill file

**Where.** A flat-file node is locked to its file's parent folder (`crates/quark-core/src/runtime/engine.rs:148-149`), and so is a workbook node (`runtime/mount/workbook.rs:66-67`). Every upload lives in that one folder (`runtime/sources.rs:17-18`). DuckDB also allows its `temp_directory`, and all engines share one, `cache/duckdb-tmp` (`runtime/dirs.rs:31-33,54-59`).

**Failure scenario.** A user opens a node on `a.csv` and runs a query pasted from a colleague or a forum: `SELECT filename, content FROM read_text('<data>/uploads/*')`. It returns every uploaded file, including other projects' data, and an export then writes it out. `glob('<cache>/duckdb-tmp/*')` plus `read_blob` reads other engines' spill files. The engine doesn't enforce the project boundary the UI shows.

**Evidence.** On default-project node `f6df…`, that query answered 200 with three rows: the node's own file, sibling `6b3a….csv`, and `a6ab….csv` from the project "probe". `duckdb_settings()` on the node shows `allowed_directories = [<cache>/duckdb-tmp/, <data>/uploads/]`. The same query on the DuckDB node and on the workspace answered 422 Permission Error, because they allow exact paths only.

**Patch.**
- Lock flat-file nodes with `lock_down_paths`, listing the file and its cache files, as workspaces already do (`runtime/mount.rs:108-126`).
- Workbook nodes attach their cache read-only, through a link in their own spill folder, before lockdown, so they can use `lock_down_dirs(&conn, &[])` (SPL-24 T10).
- Give each engine its own spill folder, `duckdb-tmp/<engine id>`, removed when the engine drops.

**Test that fails today.** In `runtime/engine/tests.rs`, put two CSV files in one folder and open a node on the first. `SELECT * FROM read_text('<second>')` must fail with a Permission Error. Today it returns the second file's bytes.

**SPL-24 T10a (ledger L120, L123).** Columnar caches are sealed read-only on publish and at startup, and every engine attaches one through a hard link in its own spill folder, so an allow-listed path can't rewrite a cache another engine reads (`runtime/engine/tests/cache_seal.rs`).

### SEC-6: P2. DuckDB runs with its configuration unlocked, extension auto-install on and no spill cap

**Where.** The lockdown ends at `enable_external_access = false` (`crates/quark-core/src/runtime/dirs.rs:72-83`). Connections open with DuckDB's default `Config` (`runtime/engine.rs:122,135`, `runtime/mount.rs:106`, `runtime/joins.rs:76`, `features/exports/copy.rs:35`).

**Failure scenario.** Today the SQL guard alone keeps `SET` statements out. A later route might run user SQL without `check_select`, or a DuckDB upgrade might widen what `json_serialize_sql` accepts. Either way, every setting that disabling external access doesn't freeze becomes writable again: `memory_limit`, `threads`, `max_temp_directory_size`, `autoinstall_known_extensions`. Separately, one heavy query from the UI may use 80% of RAM and spill until the disk is 90% full, both DuckDB defaults, which freezes the Mac. And with auto-install on, any code path that opens a file before lockdown could fetch an extension over the network.

**Evidence.** On a locked-down node, `duckdb_settings()` showed:
- `lock_configuration = false`
- `autoinstall_known_extensions = true`, `autoload_known_extensions = true`, `allow_community_extensions = true`
- `memory_limit = 12.7 GiB`, `max_temp_directory_size = 90% of available disk space`, `threads = 10`

On DuckDB 1.5.4 after `SET enable_external_access = false`, the statements `SET memory_limit`, `SET threads`, `SET max_temp_directory_size` and `SET autoinstall_known_extensions = true` still succeed, while `SET temp_directory` and re-enabling access fail. After `SET lock_configuration = true`, any further `SET` fails. DuckDB's own guidance is to lock the configuration after setup, turn off extension auto-loading and cap resources ([Securing DuckDB](https://duckdb.org/docs/current/operations_manual/securing_duckdb/overview)).

**Patch.** Open every connection with `autoinstall_known_extensions`, `autoload_known_extensions` and `allow_community_extensions` set to false, through `duckdb::Config::with`. In `lock_down`, set `max_temp_directory_size` to a fixed cap, then run `SET lock_configuration = true` as the last statement. Only setup code issues `SET` today (`dirs.rs:58,79,81`), so nothing later breaks.

**Test that fails today.** In `runtime/dirs/tests.rs`, after `lock_down_paths(&conn, &[])`, `SET memory_limit = '1GB'` must fail and `current_setting('autoinstall_known_extensions')` must be false. Today the `SET` succeeds.

**Residual.** DuckDB 1.5.4 still accepts some PRAGMAs and client-only SETs after the lock (`PRAGMA enable_verification`, `disable_optimizer`, `enable_profiling` with no argument, `force_checkpoint`; `SET search_path`, `SET schema`, `SET variable`), because they write the client config without going through it. That is upstream, and `check_select` refuses PRAGMA and SET from user SQL, so none is reachable today.

### SEC-7: P2. Failure logs keep cell values and absolute paths for three days

**Where.** `crates/quark-core/src/http/mod.rs:62-68` logs each failure's `detail`. Details carry DuckDB's error text through `relation/target.rs:38-46` and `runtime/sources.rs:22-24`, which sends `format!("{error:#}")`. Logs rotate daily and the newest three files are kept (`src-tauri/src/lib.rs:92-96`).

**Failure scenario.** A cast or filter over a column of national ID numbers fails with `Could not convert string '<value>' to INT32`. The value goes into `~/Library/Logs/ml.splitwire.quark/quark.log.<date>` and stays there for three days. When the user attaches the logs to a support request, that value and home-folder paths (`/Users/<name>/…`) leave the machine.

**Evidence.** After a probe query, the log has `request failed path=/api/nodes/f6df…/sql status=422 detail=Invalid SQL query: Conversion Error: Could not convert string 'x' to INT32 when casting from source column b`, where `x` is a cell value. Every Permission Error line carries an absolute path. The token appears nowhere.

**Patch.** Log the status, the path and an error class, such as the leading `Conversion Error`, but not the `detail`. The page still receives the full detail in the response, so users see nothing different.

**Test that fails today.** In `http/tests.rs`, capture tracing output with a test writer and make a request that fails with a detail quoting a value. The captured log must not contain that value. Today it does.

**Residual.** Logs still carry home-folder paths in io errors (`runtime/files.rs`, `dirs.rs`, `state.rs`, `src-tauri/src/downloads.rs`) and dataset IDs in the request path, which decode to source file and table names. That is lower sensitivity than cell values; a follow-up issue tracks it (L63).

### SEC-8: P2. Idle loopback connections from any local process freeze the API

**Where.** `src-tauri/src/lib.rs:72-77` serves with `axum::serve` defaults: no header-read timeout and no connection cap. macOS gives GUI apps a soft limit of 256 file descriptors.

**Failure scenario.** Any local process, from any account on a shared Mac, opens 300 TCP connections to Quark's port and sends nothing. `lsof` or a quick port scan finds the port. Quark runs out of descriptors: the API stops accepting connections, DuckDB can't open files, and the UI hangs until the other process lets go. The token doesn't help, because these sockets never send a request.

**Evidence.** `launchctl limit maxfiles` shows a soft limit of 256. The dev server serves with the same `axum::serve`. Started under `ulimit -n 256` and probed with a stdlib Python script:
- Before the flood, `GET /api/projects` answered 200.
- With 300 idle connections open, it timed out after 5 s.
- 254 of the 300 idle connections were still open after 41 s.
- After the script closed them, the request answered 200 again.

The server log shows `accept error: Too many open files (os error 24)` once a second.

**Patch.** At start-up, raise the soft `RLIMIT_NOFILE` to the hard limit. Serve through hyper-util's connection builder, which is already in the tree through axum, with an http1 `header_read_timeout` of a few seconds, so sockets that send nothing are closed.

**Test that fails today.** Serve the secured router through the new serve function with a short timeout, connect, and send nothing. Reading must return EOF within the timeout. Today the socket stays open.

**Accepted residuals (L58).**
- A flood that reopens its sockets every 10 s still holds descriptors: it needs over 10 240 sockets once the raise works, or only 256 if the hard limit is low. There is no per-peer or global connection cap (SPL-24).
- Idle keep-alive connections close after 10 s, so a request sent just as the server closes one may fail; WebKit retries idempotent requests, a POST could rarely surface a network error.
- The dev server no longer drains in-flight requests on ctrl-c; it is a dev tool.
- The macOS raise is capped at a hard-coded 10 240; if `kern.maxfilesperproc` is lower, `setrlimit` fails, a warning is logged and the limit stays.

### SEC-9: P2. The dev servers expose a tokenless API to the LAN and to DNS rebinding

**Where.**
- `frontend/vite.config.ts:6-9`: `host: '0.0.0.0'`, `allowedHosts: ['.trycloudflare.com']`, and a proxy from `/api` to `127.0.0.1:8000`.
- `crates/quark-core/src/bin/quark-dev-server.rs:74`: the router is served without `secure()`, on port 8000 by default (`:25`).
- The Python backend has no auth or Host check. `Dockerfile:17` binds it to `0.0.0.0` inside the container, and `compose.yaml:6-7` publishes it on `127.0.0.1:8000`.

**Failure scenario.** A developer runs `npm run dev` and `quark-dev-server` on café Wi-Fi. Anyone on that network opens `http://<dev-ip>:5173/api/nodes`. Vite accepts any IP address as Host, and the proxy forwards the request: they list sources with absolute paths, read data pages, and attach any `.duckdb` file on the machine by path. Separately, a web page the developer visits rebinds its own domain to 127.0.0.1 and calls `http://<that-domain>:8000/api/...`. That works because the dev server and the Python backend accept any Host. (`cargo tauri dev` also starts Vite on `0.0.0.0` through `beforeDevCommand`, which exposes the frontend source to the LAN.)

**Evidence.** Every probe in this analysis ran against the dev server with no token. Vite 8.1.4's `isHostAllowedInternal` returns true for any IPv4 or IPv6 Host header (`node_modules/vite/dist/node/chunks/node.js:16881-16893`). Its shorthand proxy sets `changeOrigin: true` (`:18640-18642`), which rewrites Host to `127.0.0.1:8000`. So a Host check on the dev server alone wouldn't stop LAN requests that come in through Vite: the Vite bind has to change.

**Patch.**
- Remove `host: '0.0.0.0'` and the tunnel entry from `vite.config.ts`, leaving Vite's loopback default. Make tunnels an explicit opt-in, such as `npm run dev -- --host`.
- In `quark-dev-server`, add the Host check alone, accepting only `127.0.0.1:<port>` and `localhost:<port>`, so pytest and the browser harness keep working without a token.
- Leave the Python backend as it is until sub-project 5. It is reachable only while its container runs.

**Test that fails today.** A dev-server test: a request with `Host: evil.example:8000` must get 403. Today it gets 200.

### SEC-10: P2. The lockfiles carry known advisories, none reachable as used

**Where.** `Cargo.lock`; `crates/quark-core/Cargo.toml:9` pins `arrow` to `=58.4.0`, `:12` pins calamine 0.36.1 and `:16` pins rust_xlsxwriter 0.99.1; `frontend/package-lock.json`; `uv.lock`.

**Evidence.** `cargo audit` (0.23.0) reports 28 vulnerabilities and 11 warnings. Grouped by crate, with reachability from reading the call sites and `cargo tree -e features`:

| Locked crate | Advisories | In the shipped app? | Reachable as used? | Fix |
|--|--|--|--|--|
| calamine 0.36.1 | RUSTSEC-2026-0436 (CFB/OLE2 panic and OOM), -0628 (.xls, .xlsb and .ods panics) | Yes | No. Quark calls only `Xlsx::new` (`workbook.rs:184`); the CFB reader runs for .xls, .xlsb and VBA extraction, which Quark never uses | 0.39 or later (breaking minor) |
| zip 8.6.0, via calamine and rust_xlsxwriter | -0367, -0368, -0369, -0546 (`extract`), -0548 (`ZipStreamReader`), -0547 (legacy decoders), -0545 (AES), -0429 | Yes | No. Only the `deflate` features are compiled, and there is no `extract`, stream reader or AES | zip 9, through calamine 0.39+ and rust_xlsxwriter 0.105 |
| zip 6.0.0 | The same | Build time only: libduckdb-sys's `DUCKDB_DOWNLOAD_LIB` path, unused with `bundled` | No | Follows duckdb-rs |
| serde_json 1.0.151 | -0650 (stack overflow on crafted nesting through `RawValue`), -0649, -0659 | Yes | Only through JSON parsed into `Value`: request bodies, which need the token, and DuckDB's own `json_serialize_sql` output | 1.0.157 |
| url 2.5.8 | -0592 (stack overflow in `Url::origin` on nested `blob:` URLs) | Yes, through tauri and wry | Needs a nested `blob:` URL from page script; `is_app_origin` parses strings and never calls `Url::origin` | 2.5.9 |
| cookie 0.18.2 | -0594 (private-cookie nonces repeat after fork) | Yes, through tauri and wry | No private cookies are used | 0.18.4 |
| tokio 1.53.2 | -0386 (`AsyncFd` I/O safety, unsound) | Yes | Quark doesn't use `AsyncFd` | 1.54.1 |
| rustix 1.1.5 | -0486 (xattr, unsound) | Yes, transitively | No xattr calls | 1.1.6 |
| arrow-data 58.4.0 | -0442 (RunEndEncoded validation, unsound) | Yes | Quark only writes Arrow IPC, so nothing decodes untrusted Arrow | 58.4.1 (change the `=58.4.0` pin) |
| rustls 0.23.45, rustls-webpki 0.103.15, webpki-roots 1.0.9 | -0346 to -0349, -0382, -0381 | Build time only: reqwest in the libduckdb-sys build script | No | `cargo update` |
| serde, serde_core and serde_derive 1.0.229; pin-project-lite 0.2.17 | Yanked | Yes | n/a | `cargo update` |
| chrono 0.4.45, chrono-tz 0.10.4 (dev), proc-macro-error 1.0.4 (build) | Unmaintained | Yes, dev, build | n/a | No fixed version; track |
| glib 0.18.5 | RUSTSEC-2024-0429 (unsound) | Linux only (parked) | n/a | With the Linux work |

`cargo update --dry-run -p serde_json -p url -p cookie -p tokio -p rustix@1.1.5 -p rustls -p rustls-webpki -p webpki-roots -p serde -p serde_core -p serde_derive -p pin-project-lite` moves 13 packages, all within semver. `Cargo.lock` was left unchanged.

npm: `npm audit --omit=dev` finds 0 vulnerabilities. The full run finds 5, all in dev tooling:
- vite 8.1.4. GHSA-rq7h-c2jc-7f22 needs a project path that equals a host path. GHSA-9jrq-w75r-8gcw needs custom middleware. The three launch-editor advisories need the editor-open endpoint. All are fixed from 8.1.6.
- devalue 5.8.1 (SSR only), postcss 8.5.18, nanoid 3.3.16 and source-map-js 1.2.1, all fixed by `npm audit fix`.

PyPI: `uvx pip-audit -r <(uv export --frozen)` finds certifi 2026.6.17 (PYSEC-2026-4320 / GHSA-6q48-6c7w-9gw2, distrusted emSign intermediates). It comes in through `httpx`, which only the dev group uses. Fixed in 2026.10.18.

**Failure scenario.** Nothing reaches these today. The risk is that the next feature inherits them. For example, adding `.xls` or `.xlsb` support with calamine 0.36 makes RUSTSEC-2026-0436 and -0628 reachable from one opened file. Or a new code path parses a downloaded JSON file into `serde_json::Value`.

**Patch.**
1. Run the `cargo update` set above, and change the arrow pin to `=58.4.1`.
2. Separately, bump calamine to 0.39 or later and rust_xlsxwriter to 0.105, with the XLSX tests in the gate.
3. Run `npm audit fix` and move vite to 8.1.6 or later.
4. Run `uv lock --upgrade-package certifi`.

**Test that fails today.** A CI step running `cargo audit --deny warnings`, with an ignore list that gives a reason for each unmaintained crate that has no fix, plus `npm audit --audit-level=high`. Both fail today.

### SEC-11: P2. CI has no audit or SBOM, and the prod-only npm audit skips the shipped Svelte runtime

**Where.**
- `.github/workflows/ci.yml` has no audit step.
- `frontend/package.json:22` lists `svelte` under devDependencies, yet its runtime ships: `dist/assets/*.js` contains `svelte.dev/e/...` error codes.
- `Cargo.toml:15` takes DuckDB from git, and its vendored C++ is outside RustSec's coverage.

**Failure scenario.** A Svelte runtime advisory is published, say an escaping bug. `npm audit --omit=dev` and `npm sbom --omit dev` both stay clean, because npm counts svelte as dev, and the vulnerable runtime ships. A CVE in DuckDB's C++ Parquet reader never shows in `cargo audit` either.

**Evidence.** `npm audit --omit=dev` found 0; the full run found 5. An SBOM is feasible today:
- `npm sbom --sbom-format cyclonedx --omit dev` produces CycloneDX 1.5 with 22 components, and svelte isn't among them.
- `uv export --frozen --no-dev --format cyclonedx1.5` produces 26 components. uv marks this as experimental.
- `cargo metadata --locked --filter-platform aarch64-apple-darwin` resolves 410 packages, which `cargo-cyclonedx` can emit. It isn't installed here.

**Patch.**
- Move `svelte` to dependencies, because it is runtime code.
- Add an `audit` job: `cargo audit` from a pinned install, `npm audit --audit-level=high`, and `pip-audit` on the exported lockfile.
- Have the bundle job write SBOMs next to the artifacts: Rust, npm, and a hand-written component for DuckDB v1.5.4 and the pinned Tauri CLI.
- Watch duckdb/duckdb's GitHub security advisories.

**Test that fails today.** The workflow pytest from SEC-1 requires an audit job. `npm sbom --omit dev` must list `svelte`. Both fail today.

### SEC-12: P2. Some versions float outside the lockfiles

**Where.**
- `frontend/package.json:20-25`: five devDependencies are set to `"latest"`.
- `Dockerfile:1,8`: base images are pinned by tag. `Dockerfile:10`: `pip install uv` takes any version.
- `.github/workflows/ci.yml:162-163`: Playwright is installed with `npm install --no-save` and `playwright install --with-deps`.

**Failure scenario.** A developer runs `npm install some-lib`. npm resolves `latest` again for vite, svelte and the svelte tooling, and the lockfile jumps a major version or picks up a release published minutes earlier. npm worms hit popular packages this way in 2025. `npm ci` then installs that lockfile in every build.

**Patch.**
- Use explicit versions in `package.json`.
- Pin the Docker images by digest and `uv` to a version.
- Put Playwright in devDependencies, so the lockfile pins it with integrity hashes.

**Test that fails today.** Extend the SEC-1 pytest: `frontend/package.json` must contain no `"latest"`. Today it has five.

### SEC-13: P2, SPL-27. Untrusted files are parsed in-process, and DuckDB treats data files as trusted

**Where.** `crates/quark-core/src/runtime/engine.rs:121-127` opens an attached or uploaded `.duckdb` in the app process; `runtime/mount.rs:171-177` attaches one; `features/sources/attach.rs:27-65` accepts any `.duckdb` or `.db` path. CSV, JSON and Parquet go through DuckDB's readers (`shared/sql.rs:16-26`), and XLSX through calamine.

**Failure scenario.** A crafted `.duckdb` or Parquet file hits a bug in DuckDB's storage or reader code. DuckDB's security policy treats SQL and data files as trusted, and it says a crafted database file can crash the process. A crash loses the work in progress. A memory-corruption bug would run code as the user, with all of Quark's file access, because there's no App Sandbox today.

**Evidence.** [DuckDB security policy](https://duckdb.org/security): the embedding application is the security boundary; opening database files from untrusted sources is discouraged. The probes in section 5 show that the file-system lockdown holds, but it doesn't address memory safety. Nothing was exploited here.

**Patch.** In SPL-27, sign with the hardened runtime and evaluate the App Sandbox with user-selected file access, which caps what a parser bug can reach. Longer term, parse untrusted files in a helper process. That is a design change, not a loop task.

**Test.** SPL-27's bundle check: `codesign -d --entitlements :- Quark.app` shows the sandbox entitlement.

### SEC-14: P1, deferred (credentials). macOS builds are unsigned and not notarized

**Where.** `src-tauri/tauri.conf.json:18-29` (no signing identity) and the bundle job at `.github/workflows/ci.yml:56-114`.

**Failure scenario.** Testers run `xattr -dr com.apple.quarantine Quark.app` on every build, which teaches them to bypass Gatekeeper. A DMG swapped in transit or on a shared drive looks exactly like ours. macOS asks again for Downloads access on every build, because the app's code identity changes.

**Patch.** Developer ID signing, notarization and stapling in the bundle job, with the secrets in a GitHub environment that requires a reviewer. This waits for credentials (L19).

### SEC-15: P1, deferred (credentials). The Windows installers and binary are unsigned

**Where.** The `nsis` and `msi` bundle targets (`src-tauri/tauri.conf.json:20`).

**Failure scenario.** Defender quarantines a build as `Trojan:Win32/Bearfoos.A!ml`, which the triage saw happen. Users learn to allow unsigned binaries, and nothing identifies the publisher.

**Patch.** Authenticode for `quark.exe`, the NSIS installer and the MSI, through Azure Trusted Signing or an OV/EV certificate. This waits for credentials (L19).

### SEC-16: P2, SPL-27. Hardened runtime and entitlements are neither configured nor checked

**Where.** `src-tauri/tauri.conf.json:28` sets only `"macOS": { "minimumSystemVersion": "12.0" }`.

**Failure scenario.** Tauri enables the hardened runtime by default (`hardened_runtime` defaults to true in tauri-utils 2.10.1), but only when it codesigns. Today's builds aren't codesigned, so another process can launch Quark with `DYLD_INSERT_LIBRARIES` and read the token and the data. Once signing lands, nothing checks that a later change doesn't add an entitlement such as `disable-library-validation`.

**Patch.** In SPL-27, add an explicit entitlements file with no exceptions: no `allow-jit`, `disable-library-validation` or `allow-dyld-environment-variables`. Check the signed app in CI with `codesign -d --entitlements :-` and `spctl -a -vv`.

### SEC-17: P2, SPL-27 (key deferred). There is no update channel for security fixes

**Where.** No updater plugin in `src-tauri/Cargo.toml`.

**Failure scenario.** The fix for SEC-3 ships, but installed copies keep the old parser until each user notices and reinstalls.

**Patch.** `tauri-plugin-updater` with signed update manifests. The updater's signing key is a credential, so that part is deferred. Until then, the app can say when a newer version exists.

### SEC-18: P1, partially fixed in batch 2b. Sparse worksheet width and repeated shared strings exhaust import memory

**Where.** `runtime/cache/workbook.rs` derives a staging table's width from the first row's
column positions. Calamine 0.36.1 parses cell positions with unchecked arithmetic: base 26 for
columns, base 10 for rows. `cell_text` copies shared strings for every cell reference, after the
inflation scan.

**Failure scenario.** A tiny worksheet containing `A1` and `ZZZZ1` asks for 475,254 columns,
allocating column names, SQL and DuckDB buffers. Seven-letter columns, or rows past `u32`, can
panic in debug (HTTP 500) or wrap in release. Separately, a 2.6 KB workbook references one
near-1 MiB shared string in 32 columns and two data rows; adding short reference rows grows
retained text without bound.

**Evidence.** Batch 2 review/recheck probes measured a wide sparse row above 1 GB, `ZZZZ1`
at 1.97 GB RSS and 17.5 GB footprint without completing, and the two-row shared-string case
at 529 MB RSS. See `docs/loop/reports/spl23-b2-recheck1.md` (N1),
`spl23-b2-recheck2.md` (P1-c), `spl23-b2b-review.md` (P1-1, P2-1), `spl23-b2b-fix1.md`,
`spl23-b2b-recheck1.md` (N1, N2) and `spl23-b2b-fix3.md`.

**Patch (batch 2b; L47, L49, L53–L55).**
- The XML preflight checks the `r` of every `<c>` and `<row>`, and the `ref` of `dimension`, with
  checked arithmetic before calamine parses them. It rejects columns past `XFD`, rows of 0 or past
  1,048,576, and a `dimension` that ends before it starts. It also rejects a duplicated attribute
  on those three tags: quick-xml's lookup takes the first `r`, while calamine keeps the last.
- Staging rejects widths above 16,384 before allocating per-column state.
- As staging reads cells, it charges their rendered text bytes against a 256 MiB budget
  (`CELL_TEXT`, L54) before cloning strings, including each shared-string reference, headers and
  lookahead. The budget covers the whole import, carried across its sheets (L55, reversing L48's
  per-sheet budget). Overflow is a 422 that names the sheet that crossed the budget and tells the
  user to save it as CSV and import that.
- The appender is flushed every 64 MiB of text, so DuckDB's own accounting holds little of the
  staged sheet. The import connection sets DuckDB's `memory_limit` to 1 GiB and spills to
  `cache/duckdb-tmp`.
- Type inference measures at most 64 columns per query: DuckDB's optimizer state sits outside
  its memory limit, and one XFD-wide aggregate query exhausted macOS's memory footprint (L51).

**Residual (open).** Process memory is bounded only through the text budget, not directly.
Staging peaks at about four times the staged text in process footprint, all outside
`memory_limit`; neither flushing nor the 1 GiB limit changes that much. The heap one sheet leaves
dirty stays for the next sheet (L54, L55), which is why the budget spans the whole import. Measured
on the debug dev server, with a 2.5 GiB footprint watchdog that never fired:
- one sheet just under the budget (256 MiB − 16 KiB of shared-string text) imports with 200 at
  1.32 GiB footprint;
- over-budget single sheets (just over, 1.25 GiB and 2.5 GiB of text, shared or inline) are
  rejected with 422 at 0.98 GiB footprint (recheck 1);
- eight such sheets in one workbook, all confirmed, are rejected with 422 at the second sheet, at
  1.32 GiB footprint. With per-sheet budgets the same file reached 2.88 GiB before the watchdog
  killed the server.

An import just under the budget leaves about 745 MB of cache on disk, and the budget caps every
import there, since it caps the text all its sheets stage. A rejected import leaves only its
upload. Spill to `duckdb-tmp` still has no `max_temp_directory_size`. **Watch item (SPL-24):**
whether separate imports, one after another, grow the footprint, which would mean real retention.

**Tests.** The workbook memory tests pin the width boundary, column and row overflow in cell
references, `<row r>` and `dimension`, a reversed `dimension`, the row bounds 0 and 1,048,576,
a duplicated `r` on a cell, exact-fit text budgets, the 256 MiB budget value, the 422 advice for
an over-budget sheet, UTF-8 header bytes and the periodic appender flush. An import test checks
that two sheets, each under the budget alone, are rejected together, with a 422 that names the
second. Import-connection tests check the memory limit and the spill directory. A cross-batch test preserves column order
and inferred types across the 64-column measure batches.

The maximum-width residual is accepted (L52): a 16,384-column sheet imports with 200 in 18.6 s
at 2.55 GiB RSS and 1.92 GiB footprint. Remaining wide-column costs stay with SPL-24.

## 7. Accepted risks

- The token lives as long as the process and is never rotated. Rotating it would protect nothing: the only holder is the page.
- Debug builds also accept the origin `http://localhost:5173`. A local process that grabs port 5173 before Vite starts would get the token in a debug session. This is dev-only, and that process is already on the machine.
- Release builds honor `QUARK_DATA_DIR` and `QUARK_SELF_TEST` (`src-tauri/src/lib.rs:44`, `src-tauri/src/self_test.rs:48`). Setting them takes control of the user's environment, which already means same-user access.
- Uploads have no size cap (`features/sources/routes.rs:26,44`), and queries have no time limit. Both need the token, meaning the user's own actions, and closing a request cancels its query.

## 8. Reproducing the probes

1. Build: `cargo build -p quark-core --bin quark-dev-server --locked`.
2. Run: `quark-dev-server --data-dir <tmp>/data --cache-dir <tmp>/cache --port 0`. It prints `QUARK_LISTENING 127.0.0.1:<port>`.
3. Sources: upload with `curl -F 'file=@a.csv;filename=a.csv' <base>/api/nodes/upload`. Attach with `curl -H 'content-type: application/json' -d '{"path":"<abs>.duckdb"}' <base>/api/nodes/attach`. Create a project with `POST /api/projects`, then use the project's `/sources/upload` and `/sources/attach`.
4. SQL: `curl -H 'content-type: application/json' -d "$(jq -n --arg sql "$SQL" '{sql:$sql,page_size:20}')" <base>/api/nodes/<node or project_ id>/sql`.
5. Crafted files: build the DuckDB files with the repo's `.venv` (duckdb 1.5.4). Build the XLSX with Python's `zipfile`: a minimal workbook, plus a `sharedStrings.xml` written in 1 MiB chunks.
6. Memory: `/usr/bin/time -l quark-dev-server …`, then upload, then `pkill -INT`, then read `maximum resident set size`.
7. Descriptors: run the server under `ulimit -n 256`, open 300 idle sockets with `socket.create_connection`, and time a `GET /api/projects`.
8. Audits:
   - `cargo audit`
   - `npm audit --omit=dev`, then `npm audit`
   - `uv export --frozen --no-emit-project --all-groups --format requirements-txt -o r.txt && uvx pip-audit -r r.txt --disable-pip --no-deps`
