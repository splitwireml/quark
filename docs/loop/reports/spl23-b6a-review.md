# SPL-23 b6a review

**Verdict: ship.** There are no P0 or P1 findings. The P2s are rulings or follow-ups, not fixes this diff needs.

## Gate (rerun here)
- `uv run pytest -q tests/test_ci_supply_chain.py`: 43 passed.
- `cargo build --workspace --locked`: ok.
- `docs/loop/gate.sh quick`: GATE PASSED.
- Also run: `cargo audit --deny warnings` exits 0; `npm audit --audit-level=high` finds 0; `uv export --frozen` piped to `pip-audit==2.10.1 --disable-pip` finds no known vulnerabilities.

## Checks
1. **Versions.**
   - **Cargo.lock.** Only patch bumps, no packages added or removed. The new edges are serde_json taking `foldhash 0.2.0`, which was already in the lock, and cssparser-macros 0.7.1 resolving `syn 2.0.119` in place of 3.0.6. Its manifest allows `>=2,<4`, and it's a build-time proc macro.
   - **Pinned crates (L64).** calamine stays at 0.36.1, rust_xlsxwriter and quick-xml are untouched, and zip stays at `=8.6.0` (deflate features only, checked with `cargo tree -e features`). arrow is `=58.4.1`, its subcrates are at 58.4.2, and there's one arrow in the tree, shared with duckdb.
   - **npm lockfile.** No major bumps. vite goes 8.1→8.4 and rolldown 1.1→1.4. There is one new transitive package, `napi-windows-process-start-time` 0.1.0. It's an optional dependency of vite, win32-only, and its maintainer is sapphi-red of the Vite core team. The `@emnapi/*` and `@napi-rs/wasm-runtime` packages drop out. svelte and its own dependencies lose `dev: true`. `fsevents` (under playwright) is the only new install script, and it runs on macOS only.
   - **uv.lock.** Only certifi moves.
   - **Changelogs.** tokio 1.54 raises its MSRV to 1.85; ours is 1.97. It also adds panics on zero capacity (`BufReader`, `max_io_events_per_tick`, `set_max_buf_size`, `copy_bidirectional_with_sizes`), and we call none of those. arrow-ipc has one behavior change: see P2-1. arrow-schema's error strings changed, and arrow-cast, -select, -ord, -row, -string and -arith have no source diff.
2. **Ignore list.** I ran the audit without `.cargo/audit.toml` and every ignored ID still fires, so none is dead. Each has a reason comment. The zip reasons hold: 0367/0368/0369/0429/0546 are `extract`-only, 0548 is `ZipStreamReader`, 0545 needs `aes-crypto` and 0547 needs `legacy-zip`. Our own `check.rs` only uses `ZipArchive::new` and reads by entry. zip 6.0.0 is a build-dependency of libduckdb-sys only (`cargo tree -e normal` prints nothing). The calamine reasons match SEC-10's reachability table. Nothing reachable is ignored.
3. **The CI audit job.**
   - Actions are pinned by SHA, and the setup-uv v5.4.2 and checkout v4.4.0 SHAs match their tags (`git ls-remote`). cargo-audit is pinned at 0.23.0 `--locked` and pip-audit at 2.10.1.
   - In both `ci.yml` and `gate.sh`, `PLAYWRIGHT_MODULE` points at `frontend/node_modules/playwright/index.mjs`. The live job runs `npm ci` in `frontend` before `npx playwright install --with-deps webkit`, so npx resolves the locked 1.56.1 rather than fetching one. gate.sh still downloads the webkit browser. The lockfile has integrity hashes for playwright and playwright-core.
4. **Docker.** The anonymous registry HEADs return exactly the pinned index digests: `node:22-alpine` gives `sha256:2dcba0c1…c498` and `python:3.13-slim` gives `sha256:168d3a5d…82a7`. `uv==0.13.14` is the current PyPI release.
5. **Svelte moved to dependencies: build output.** I built HEAD and the working tree in scratch. Both transform 450 modules with no new warnings. CSS is byte-identical at 149,207 bytes, and the fonts and `index.html` are identical. JS goes from 1,046,192 to 1,044,610 bytes (−1,582, about −0.15%), which is rolldown 1.4, not svelte (same 16 `svelte.dev/e/` codes).

## Findings

**P2-1. The arrow-ipc 58.4.2 writer drops all-valid bitmaps.**
- `writer.rs` now writes a 0-length validity buffer for any column with `null_count == 0`. Before, it wrote a full all-true bitmap.
- **Failure scenario:** an IPC consumer that reads the validity buffer without checking `nullCount`, such as a hand-written decoder or an older reader, indexes past an empty buffer.
- **Status:** today's consumers are safe. apache-arrow JS 21.2.0's `readNullBitmap` returns an empty array when `nullCount <= 0`, pyarrow follows the spec, the live and pytest-against-Rust suites pass, and `frontend/src` has no custom bitmap reads.
- **Action:** record it in the ledger. No code change.

**P2-2. `npm audit --audit-level=high` passes new moderate and low advisories.**
- cargo audit (`--deny warnings`) and pip-audit fail on any advisory; npm fails only on high or critical.
- **Failure scenario:** a moderate Svelte runtime escaping advisory, the exact SEC-11 case, is published, and CI stays green.
- The SEC-10 text specifies `high`, so the orchestrator should rule on it: keep it, or lower it to `moderate`. Lockfile-only `npm audit` is cheap, so `moderate` would cost little.

**P2-3. The audit job is slow and network-bound.**
- **Slow:** `cargo install cargo-audit` compiles from source on every push, with no cache and the runner's unpinned stable rustc. That's a few minutes, and a new rustc could break the build of 0.23.0.
- **Network:** the advisory-db clone, the npm bulk advisory endpoint and the PyPI/OSV lookups have no retry. The npm in the job is the runner image's default, because there's no `setup-node`.
- **Failure scenario:** a GitHub or registry blip turns an unrelated PR red.
- **Suggestion (later):** install cargo-audit with a SHA-pinned `taiki-e/install-action`, or add `rust-cache`; add `setup-node` (node 22) as the other jobs do; or move the job to `schedule:` plus `push` to main. It's acceptable as it stands.

**P2-4. SEC-11 isn't fully closed: there's no SBOM.**
- The SBOM step went to SPL-27 under L64. The code worker found that `npm sbom` (npm 10.9.8) leaves out svelte even with svelte in dependencies, so SEC-11's "npm sbom must list svelte" check still can't pass with npm's generator.
- **Failure scenario:** SEC-11 is marked done while its stated test remains unmet.
- **Action:** make sure the SPL-27 ticket carries this note, including the npm finding and the need for a different generator or a hand-written component list.

**Nit-5.** `Dockerfile` installs `pip install uv==0.13.14` with a pinned version but no hash. `COPY --from=ghcr.io/astral-sh/uv:0.13.14@sha256:…` would pin its integrity too. SEC-12 asked only for a version.

**Nit-6.** In CI, `setup-uv` has no `version:`, so every job, the new audit job included, uses the latest uv. This was there before the diff.

**Nit-7.** Playwright in devDependencies means every `npm ci` now installs playwright and playwright-core: core, bundle, frontend, live and the Docker builder stage. No browser download comes with it. That cost is accepted under L65 and is noted here only so it isn't a surprise.

**Nit-8.** The ignore comments tag the zip IDs "6b, L64", but they will still be needed for zip 6.0.0 after 6b, until duckdb-rs moves. The 6b brief should tell its worker to drop the calamine IDs, keep the zip IDs and rewrite their comments to name duckdb-rs.
