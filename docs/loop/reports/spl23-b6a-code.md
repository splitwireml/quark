# SPL-23 b6a code

All 11 red tests pass (`tests/test_ci_supply_chain.py`: 43 passed). `docs/loop/gate.sh full` passed, live job included (Playwright now from `frontend/node_modules`). `cargo build --workspace --locked` ok. `cargo audit --deny warnings` exit 0, `npm audit --audit-level=high` 0 vulnerabilities, `pip-audit` on `uv export --frozen` no known vulnerabilities.

## Version changes
- **Rust** (`cargo update -p` set from SEC-10, plus `url --precise 2.5.9`, which the plain set left at 2.5.8): arrow `=58.4.0` -> `=58.4.1` (arrow-* subcrates 58.4.0 -> 58.4.2), serde_json 1.0.151 -> 1.0.157, url 2.5.8 -> 2.5.9 (form_urlencoded 1.2.2 -> 1.2.3), cookie 0.18.2 -> 0.18.4, tokio 1.53.2 -> 1.54.2, rustix 1.1.5 -> 1.1.6, rustls 0.23.45 -> 0.23.49, rustls-webpki 0.103.15 -> 0.103.17, webpki-roots 1.0.9 -> 1.0.12, serde/serde_core/serde_derive 1.0.229 -> 1.0.230, pin-project-lite 0.2.17 -> 0.2.19. calamine, rust_xlsxwriter, quick-xml untouched (6b).
- **npm**: `npm audit fix` moved vite 8.1.4 -> 8.4.2 (the `latest` spec allowed it), devalue 5.8.1 -> 5.9.4, postcss 8.5.18 -> 8.5.35, nanoid 3.3.16 -> 3.3.20, source-map-js 1.2.1 -> 1.3.0, plus rolldown 1.1.5 -> 1.4.0, lightningcss 1.32 -> 1.33, picomatch 4.0.5 -> 4.0.7. `latest` replaced by lockfile versions: vite-plugin-svelte 7.2.0, @tsconfig/svelte 5.0.8, svelte-check 4.7.2, vite 8.4.2. svelte 5.56.4 moved to dependencies. playwright 1.56.1 added to devDependencies (L65).
- **Python**: certifi 2026.6.17 -> 2026.11.20.
- **Docker**: `node:22-alpine@sha256:2dcba0c1…c498`, `python:3.13-slim@sha256:168d3a5d…82a7` (index digests, `docker buildx imagetools inspect`, matched the anonymous registry HEAD). `uv==0.13.14` (current PyPI release).
- **CI tools**: cargo-audit 0.23.0 (`--locked`), pip-audit 2.10.1.

## Advisories cleared
- Rust: serde_json RUSTSEC-2026-0649/-0650/-0659, url -0592, cookie -0594, tokio -0386, rustix -0486, arrow-data -0442, rustls/rustls-webpki/webpki-roots -0346..-0349/-0381/-0382, yanked serde* and pin-project-lite.
- npm: vite GHSA-rq7h-c2jc-7f22, GHSA-9jrq-w75r-8gcw, three launch-editor advisories; devalue, postcss, nanoid, source-map-js (GHSA-68fv-2mgg-jv7q).
- PyPI: certifi PYSEC-2026-4320 / GHSA-6q48-6c7w-9gw2.

## Advisories ignored (`.cargo/audit.toml`, each with a reason comment)
- calamine 0.36.1: RUSTSEC-2026-0436, -0628. "6b, L64".
- zip 8.6.0 (calamine, rust_xlsxwriter) and zip 6.0.0 (libduckdb-sys build script only, follows duckdb-rs): RUSTSEC-2026-0367, -0368, -0369, -0429, -0545, -0546, -0547, -0548. "6b, L64"; no extract/stream reader/AES/legacy decoders compiled. Note: audit.toml ignores by ID, so when 6b moves zip 8 to 9, zip 6.0.0 still needs these IDs until duckdb-rs moves.
- Unmaintained, no fix: chrono RUSTSEC-2026-0543, chrono-tz (dev) -0555, proc-macro-error (build) RUSTSEC-2024-0370.
- glib 0.18.5 RUSTSEC-2024-0429: Linux only, parked with the Linux work.

## CI and gate
- New `audit` job (ubuntu-22.04, actions SHA-pinned): `cargo install cargo-audit --version 0.23.0 --locked`, `cargo audit --deny warnings`, `npm audit --audit-level=high` in `frontend` (whole tree), `uv export --frozen` + `uvx --from pip-audit==2.10.1 pip-audit --disable-pip`.
- live job and `gate.sh full`: side install of playwright dropped; `npx playwright install [--with-deps] webkit` from `frontend`; `PLAYWRIGHT_MODULE` points at `frontend/node_modules/playwright/index.mjs`.

## Not done
- **SBOM step skipped (to SPL-27, per L64)**: not cheap. Rust needs cargo-cyclonedx (not installed), and `npm sbom` (npm 10.9.8) leaves out svelte even with svelte in dependencies and without `--omit dev`, so SEC-11's "npm sbom must list svelte" check would still fail; needs a different generator or the hand-written component list.

## Changed files
```
 M .github/workflows/ci.yml
 M Cargo.lock
 M Dockerfile
 M crates/quark-core/Cargo.toml
 M docs/loop/gate.sh
 M frontend/package-lock.json
 M frontend/package.json
 M uv.lock
?? .cargo/audit.toml
?? docs/loop/reports/spl23-b6a-code.md
```
(Pre-existing from earlier workers, not mine: docs/loop/ledger.md, docs/loop/workers-log.md, tests/test_ci_supply_chain.py, docs/loop/briefs/spl23-b6a-*.md, docs/loop/reports/spl23-b6a-tests.md.)
