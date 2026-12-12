# SPL-23 analysis report

Worker `spl23-analysis`, 2026-12-11. Analyzed commit `bd25cbe` on `rust-desktop/macos-backlog`. Full write-up: `docs/security/threat-model.md`.

## Summary

There is no P0. A web page can't use the loopback API: the token, the Host check and CORS hold, and the 13 guard tests pass. The SQL route admits only one SELECT. The DuckDB lockdown held against every probe on three engine kinds: reads outside the allow-list, `..` escapes, `ATTACH`, `INSTALL`, `LOAD`, `COPY TO`, `SET`, `read_text`, `glob` and `https://`. A crafted DuckDB file couldn't read files through its views or fetch an extension when it opened. The Tauri IPC surface is empty.

The real gaps:
- The release pipeline: an unpinned Tauri CLI and actions pinned by tags, with no `permissions:` block.
- A crafted 257 KB XLSX makes Quark use 827 MB on upload, before any sheet is read.
- Several defense-in-depth items. The engines don't enforce isolation between projects, DuckDB's configuration isn't locked, failure logs keep cell values, any local process can freeze the API with idle sockets, and the dev servers expose a tokenless API to the LAN.

The audits found no advisory reachable in the shipped app as it is used. `cargo audit` reports 28 vulnerabilities, all in unused code paths or build-only crates. `npm audit --omit=dev` finds 0, while the full run finds 5, all in dev tooling. `pip-audit` finds certifi, which only dev tooling uses. An SBOM is feasible today for npm, uv and cargo.

## Count by severity

| Severity | Total | Now | SPL-27 | Deferred (credentials) |
|--|--|--|--|--|
| P0 | 0 | 0 | 0 | 0 |
| P1 | 5 | 3 (SEC-1, -2, -3) | 0 | 2 (SEC-14, -15) |
| P2 | 12 | 9 (SEC-4 to -12) | 3 (SEC-13, -16, -17) | the updater key in SEC-17 |

## Suggested patch batches

Each batch is one loop task. Run them in this order. Batches 2 and 6 both touch `Cargo.lock`, so 6 runs after 2.

| # | Task | Findings | Files | Test the tests worker writes first |
|--|--|--|--|--|
| 1 | CI supply chain (P1) | SEC-1, SEC-2 | `.github/workflows/ci.yml`, `frontend/package.json`, `frontend/package-lock.json`, new `tests/test_ci_supply_chain.py`, new `.github/dependabot.yml` | Plain-text pytest: every `uses:` pinned to a 40-hex SHA, a top-level `permissions:`, no `npx --yes`, `@tauri-apps/cli` in the lockfile with an integrity hash. CI proves the pins on the next push (as in L17). |
| 2 | XLSX budget (P1) | SEC-3 | `runtime/cache/workbook.rs` and its tests, `crates/quark-core/Cargo.toml` (direct `zip` dependency at the locked 8.6.0), an upload route test | A workbook whose shared strings inflate past the test budget fails the check and the upload answers 422. Today: `Ok(["Sheet1"])` and 201. |
| 3 | Shell start-up (P2; the issue names the CSP) | SEC-4, SEC-8 | `src-tauri/src/lib.rs`, `src-tauri/src/self_test.rs`, a serve helper in `crates/quark-core/src/http` shared with the dev server | The policy names only the bound port; a self-test fetch to another port raises `securitypolicyviolation`; a socket that sends nothing is closed within the timeout. |
| 4 | DuckDB hardening (P2) | SEC-5, SEC-6 | `runtime/dirs.rs`, `runtime/engine.rs`, `runtime/mount/workbook.rs`, the connection opens in `runtime/mount.rs`, `runtime/joins.rs` and `features/exports/copy.rs`, plus tests | A node can't `read_text` a sibling upload; after lockdown, `SET memory_limit` fails and auto-install is off. Needs the full gate, because the SPL-21 speed gates run there. |
| 5 | Logs and dev servers (P2) | SEC-7, SEC-9 | `crates/quark-core/src/http/mod.rs`, `crates/quark-core/src/bin/quark-dev-server.rs`, `frontend/vite.config.ts`, plus tests | Captured logs don't contain a quoted cell value; the dev server answers 403 to `Host: evil.example:8000`. |
| 6 | Dependencies and audit (P2) | SEC-10, SEC-11, SEC-12 | `Cargo.lock` (the `cargo update` set), the arrow pin `=58.4.1`, calamine 0.39+ and rust_xlsxwriter 0.105, `frontend/package.json` and its lockfile (`npm audit fix`, explicit versions, `svelte` moved to dependencies, Playwright as a devDependency), `uv.lock` (certifi), a CI audit job with SBOM artifacts, Dockerfile digests | `cargo audit --deny warnings` with a reasoned ignore list, `npm audit --audit-level=high`, `npm sbom --omit dev` lists svelte, and no `"latest"` in `package.json`. Needs the full gate. If the calamine bump moves XLSX parity, split it into its own task. |

Not loop tasks now:
- **SPL-27:** SEC-13 (App Sandbox evaluation, with process isolation as a later design item), SEC-16 (entitlements, checked in CI) and SEC-17 (an updater).
- **Waiting for credentials (L19):** SEC-14 (Developer ID signing and notarization) and SEC-15 (Authenticode).

## Rulings to log

These are the defaults I'd pick; the orchestrator decides.
- **XLSX budget:** 256 MiB of inflated bytes for each part calamine loads whole, and 1 GiB in total. Worksheets stream, so they don't count.
- **Spill cap:** a fixed `max_temp_directory_size`, for example 32 GiB, instead of DuckDB's 90% of free disk. Revisit with SPL-24 if large sorts hit it.
- **Header-read timeout** on the loopback API: 10 s.
- **Python backend:** no Host check now. It stays as it is until sub-project 5 (L23), and it is reachable only while its container runs.

## What I ran

- **Code.** Read `http/secure.rs`, `src-tauri/src/lib.rs`, `runtime/dirs.rs`, the engine, mount, upload, attach, workbook and export code, `tauri.conf.json`, the frontend transport, `vite.config.ts` and `ci.yml`.
- **Audits.** `cargo audit` (cargo-audit 0.23.0, installed with `cargo install --locked`); `npm audit --omit=dev` and the full `npm audit`; `uvx pip-audit` against `uv export --frozen`; `cargo update --dry-run`, which left `Cargo.lock` unchanged.
- **Guard tests.** `cargo test -p quark-core --locked --lib http::secure`: 13 passed.
- **Live probes.** All against `target/debug/quark-dev-server` built from this commit, with scratch data dirs outside the repo:
  - 21 SQL probes on each of three engines, plus settings, extension, malicious-view, side-effect and file-name probes.
  - A crafted DuckDB file needing the `inet` extension, opened under an empty `HOME`.
  - A memory measurement with `/usr/bin/time -l` on a crafted XLSX against a control.
  - An idle-socket flood under `ulimit -n 256`.
- **SBOM feasibility.** `npm sbom` (CycloneDX 1.5, 22 components), `uv export --format cyclonedx1.5` (26 components) and `cargo metadata` (410 packages).

No repo file changed other than these two documents. The scratch probes, fixtures and servers lived in the session scratchpad, and the servers are stopped.
