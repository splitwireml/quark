# SPL-27 code (worker spl27-code)

**Result:** 15/15 in `tests/test_release_packaging.py` pass (11 were red), and 70/70 with `tests/test_ci_supply_chain.py`. `docs/loop/gate.sh quick` passed. No tests changed.

## Changes
1. **Version:** removed `version` from `src-tauri/tauri.conf.json`. tauri-utils 2.10.1 `Config::version` doc: "If removed the version number from `Cargo.toml` is used"; codegen falls back to `env!("CARGO_PKG_VERSION")`, which resolves `version.workspace = true`. The debug bundle's Info.plist shows `CFBundleShortVersionString` and `CFBundleVersion` at 0.1.0. `frontend/package.json` already at 0.1.0; unchanged.
2. **Signing:** `src-tauri/entitlements.plist` is an empty `<dict/>`. `bundle.macOS` sets `signingIdentity: "-"`, `hardenedRuntime: true` (explicit, the default) and `entitlements: "entitlements.plist"`.
3. **CI, bundle job** (`.github/workflows/ci.yml`):
   - `Check signature and entitlements` (macOS only): `codesign --verify --strict`, `codesign -dv` + grep for `runtime` in the flags, `codesign -d --entitlements - --xml` (not `:-`, which codesign now flags as deprecated), and fails on any `com.apple.security.cs.*` key.
   - `Write SBOMs` (macOS only): `cargo install cargo-cyclonedx --version 0.5.10 --locked`, then `cargo cyclonedx --manifest-path src-tauri/Cargo.toml --format json --spec-version 1.5` → `target/sbom/quark-rust.cdx.json` (409 components locally, including quark-core, duckdb, calamine, tauri). npm: `npx @cyclonedx/cyclonedx-npm@7.0.1 --omit dev` → `target/sbom/quark-npm.cdx.json`, and the step greps for svelte.
   - The one upload step now uploads `${{ matrix.artifacts }}` plus `target/sbom/*.cdx.json` under the same name. On Windows and Linux the SBOM glob matches nothing, and the installers still match.
4. `docs/release-notes/0.1.0.md`.
5. `docs/security/app-sandbox-evaluation.md` (SEC-13). Recommends option 2 (sandbox + user-selected files + bookmarks) together with Developer ID (SEC-14). Until then, stay on the hardened runtime only.

## Rulings to log
- **npm SBOM tool: cyclonedx-npm, not `npm sbom`.** The L66 svelte gap still happens: locally `npm sbom --sbom-format cyclonedx --omit dev` (npm 10.9.8) gives 22 components with **no svelte**, even though svelte is in `dependencies` and the lockfile has no `dev` flag on it. `@cyclonedx/cyclonedx-npm@7.0.1 --omit dev` gives 44 components with svelte, and no vite, typescript, playwright or tauri CLI. The CI step asserts svelte is present.
- **npx without `--yes`** (SEC-1 test bans it): npx assumes yes in CI. It's pinned by version only, with no lockfile integrity. Moving it into devDependencies would add a lockfile hash; I left that out because it's outside the brief's files.
- The Rust SBOM uses the host target (aarch64-apple-darwin on the runner); the x86_64 half of the universal build has the same macOS dependency set. `cargo cyclonedx` also writes `crates/quark-core/quark-rust.cdx.json` in CI's checkout; it isn't uploaded.
- Release notes: unsigned-app instructions cover both macOS ≤14 (right-click → Open) and 15+ (System Settings → Privacy & Security → Open Anyway, because Sequoia dropped the right-click bypass). The reporting channel is "the person or channel you got this build from", since none is decided.

## Hardened runtime check (local, debug bundle)
- `df`: 21 GiB free before the build. `node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --bundles app` → exit 0, 138 MiB `Quark.app`.
- `codesign --verify --strict`: valid. `codesign -dv`: `flags=0x10002(adhoc,runtime)`, `Signature=adhoc`, `Identifier=ml.splitwire.quark`. Entitlements: `<dict></dict>`.
- `otool -L`: system libraries only, so library validation can't block a dylib.
- `QUARK_SELF_TEST=1 QUARK_DATA_DIR=<scratch> .../Quark.app/Contents/MacOS/quark` → **exit 0**. That covers WKWebView, the guarded API, the CSP step and the blob download to Downloads. The only stderr is WebKit's `sandbox_extension_issue_file failed for : 2`, which is noise.
- The self-test never opens DuckDB, so I ad-hoc signed a copy of `target/debug/quark-dev-server` with `-o runtime` and this empty entitlements file. Then I uploaded a CSV, listed datasets and ran a filtered query: all 200, correct rows. The bundled DuckDB runs under the hardened runtime with **no entitlement needed**.
- Not checked: the universal release build, and launching from a quarantined DMG (Gatekeeper). Those are for SPL-28 QA and CI.
- Cleanup: deleted the debug bundle (`target/debug/bundle`) and the scratch files. The Tauri CLI rewrote `src-tauri/Cargo.toml` during the build (`tauri = { version = "2.12", features = [] }`, no semantic change); I reverted it with `git checkout -- src-tauri/Cargo.toml`. CI's build will make the same rewrite in its checkout, which is harmless.

## Changed files (`git status --short`)
```
 M .github/workflows/ci.yml
 M src-tauri/tauri.conf.json
?? docs/release-notes/0.1.0.md
?? docs/security/app-sandbox-evaluation.md
?? src-tauri/entitlements.plist
?? docs/loop/reports/spl27-code.md
```
These were already there from the orchestrator and the test worker, and I didn't touch them: `docs/loop/ledger.md`, `docs/loop/workers-log.md`, `docs/loop/briefs/spl27-{code,tests}.md`, `docs/loop/reports/spl27-tests.md`, `tests/test_release_packaging.py`.
