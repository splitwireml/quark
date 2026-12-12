# SPL-27 review (worker spl27-review)

**Verdict: ship.** No P0 or P1 findings. There are six P2s and two nits, all cheap. The fix round can take them or log them.

**Gate:** `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q` gives 70 passed. `docs/loop/gate.sh quick` gives `GATE PASSED`.

## Evidence

### 1. Version comes from Cargo
I rebuilt the bundle locally from the existing debug binary with `tauri.js bundle --debug --bundles app,dmg` (CLI 2.12.1):
- The CLI named the DMG `Quark_0.1.0_aarch64.dmg`. `bundle_dmg.sh` then failed locally, which is the usual Finder/AppleScript step on a headless session. The file name had already been resolved. CI has built DMGs before.
- In `Quark.app/Contents/Info.plist`, both `CFBundleShortVersionString` and `CFBundleVersion` are `0.1.0`. Since `tauri.conf.json` no longer has a version, the only source is `version.workspace = true` → `0.1.0`.
- At runtime, `tauri-codegen-2.7.1/src/context.rs:255-259` falls back to `env!("CARGO_PKG_VERSION")` for `PackageInfo.version`. The plist that codegen embeds in the binary (lines 304-311) has no version key when the config has none. That only affects unbundled `tauri dev` runs, so it doesn't matter.
- Side effect: the CLI rewrote `src-tauri/Cargo.toml` (`tauri = { version = "2.12", features = [] }`). I restored it with `git checkout`, and its shasum matches the original.

### 2. Signing
- `src-tauri/entitlements.plist` is an empty `<dict/>`, so there are no exceptions.
- On the bundle I built: `codesign --verify --strict` passes, `flags=0x10002(adhoc,runtime)`, `Signature=adhoc`, `Identifier=ml.splitwire.quark`, entitlements `<dict></dict>`.
- **CI check, tested with fixtures.** I ran the step's script under `bash -e`, which is GitHub's default for a `run` with no `shell`, against five ad-hoc-signed universal `.app` fixtures. The app path is the only change from the CI step.

  | Fixture | Exit | Expected |
  |---|---|---|
  | runtime, empty entitlements | 0 | pass |
  | no runtime | 1 | fail ✔ |
  | runtime + `cs.allow-jit` | 1 | fail ✔ |
  | unsigned bundle | 1 | fail ✔ (`--verify`) |
  | runtime + `get-task-allow` | **0** | see P2-1 |

  The pipe `codesign -dv | tee` hides a codesign failure, because there's no `pipefail`. The `grep` that follows still fails, so the step fails anyway. The path `target/universal-apple-darwin/release/bundle/macos/Quark.app` matches the matrix's `app` path, and the cargo target directory is at the workspace root. The quoting is correct.
- **What ad-hoc signing changes for users:**
  - **Gatekeeper gets better.** A quarantined app whose bundle isn't sealed (no `_CodeSignature`; only the linker-signed arm64 slice) gets "Quark is damaged and can't be opened" on Apple silicon. That message has no Open Anyway path, so the user needs `xattr` in Terminal. With the bundle ad-hoc signed and sealed, Gatekeeper shows "Apple could not verify…", and the release notes' Open / Open Anyway steps work.
  - **Downloads prompts don't change.** TCC stores an ad-hoc app's code requirement as its cdhash. The cdhash changes on every build, so each update looks like a new app to TCC and asks again for Downloads. A linker-signed, unsigned build is keyed by cdhash too, so this is no worse than before. Within one version the grant sticks. A stable Team ID requirement, and with it no re-prompts, waits for Developer ID (SEC-14). The release notes say this correctly.

### 3. SBOM
I installed the pinned tool into scratch with `cargo install cargo-cyclonedx --version 0.5.10 --locked` and ran CI's commands.
- **Rust:** 409 components, with root `quark`. They include quark-core, duckdb, libduckdb-sys, calamine, zip, tauri, wry, axum, tokio and objc2. No Windows or Linux crates are in it. It also writes `crates/quark-core/quark-rust.cdx.json`, which isn't uploaded and does no harm. The default target is the host only: see P2-2.
- **npm:** `@cyclonedx/cyclonedx-npm@7.0.1 --omit dev` gives 44 components, svelte included, plus the codemirror, lezer, apache-arrow and fontsource packages. There's no vite, typescript or playwright. The step's `grep -q '"name": "svelte"'` matched.
- **Pinning:** `cargo install` is exact-versioned and `--locked`. `npx` is pinned by version only: see P2-4.
- **Upload:** the SBOMs go in the same `upload-artifact` step as the DMG, under the same name, so they upload together. The directory layout changes, though: see P2-3.
- **Local dry run:** the bundle job runs only on `workflow_dispatch` or `main`, but both new steps can be checked locally, and I did. The signature script is the fixture table above, and the SBOM commands are as listed here. What I couldn't check locally is the universal release build and the upload step. That needs a `workflow_dispatch` run on this branch before merge. I recommend one.

### 4. Release notes
I checked each claim against the code:
- **Formats.** The file inputs accept csv, tsv, parquet, json, ndjson, jsonl, xlsx, duckdb and db. ✔ except `.xls`: see P2-5.
- **Exports** go to Downloads (`src-tauri/src/downloads.rs`). ✔
- **Excel limit:** `CELL_TEXT = 256 << 20` per import (`workbook.rs:61`, L55). ✔ It's MiB, not MB, but that's fine for users.
- **macOS 12 or later:** `minimumSystemVersion` and `MACOSX_DEPLOYMENT_TARGET`. ✔
- **Universal build.** ✔
- **Data kept across upgrades:** the data folder comes from the identifier. ✔
- **Logs path:** `app_log_dir()` gives `~/Library/Logs/ml.splitwire.quark`. ✔
- **"Logs … never the contents of your files":** it's true, but logs do hold file names, table names and home paths (L63, the SEC-7 residual). See P2-6.
- **Unsigned-app steps.** Both are correct:
  - macOS 14 and earlier: right-click → **Open** → **Open**.
  - macOS 15 and 26: Sequoia removed the right-click bypass. The path is System Settings → Privacy & Security → **Open Anyway**. See nit N2.
- **Tone:** clear and written for users. There's no internal jargon: no ledger IDs, SEC numbers or crate names.

### 5. App Sandbox evaluation
It's correct on the main points:
- Attaching by typed path is real (`attach.rs`, App.svelte's `attachPath`).
- Bookmarks are needed for reopening sources.
- Views across files in an attached DB break.
- Downloads needs `downloads.read-write`.
- The container move and migration manifest are right.
- The loopback server needs `network.server`.
- DuckDB autoload and autoinstall are off, and external access is locked (`dirs.rs:58-59,126-127`).

The recommendation is sound: option 2, bundled with SEC-14, and stay on the hardened runtime until then. There are two wording fixes in P2-6.

## Findings

**P2-1: The entitlement check misses `get-task-allow` and every other entitlement that isn't `cs.*`.**
- *Scenario:* someone adds `com.apple.security.get-task-allow`, for example copied from a debug setup. CI passes, as the fixture shows (exit 0). Any local process can then attach to Quark and inject code, which is exactly what the hardened runtime is meant to stop, and notarization will reject the build later (SEC-14).
- *Fix:* make the check require the entitlements to be empty. Any non-empty `<dict>` fails, and a future sandbox entitlement then has to update the check on purpose. The CI step could be `grep -q '<dict></dict>\|<dict/>'`. Alternatively, add `get-task-allow` to the grep and to the pytest's `FORBIDDEN_ENTITLEMENTS`.

**P2-2: The Rust SBOM misses x86_64-only crates in the universal binary.**
- *Scenario:* `cargo cyclonedx` defaults to the host target (aarch64 on the runner). With `--target x86_64-apple-darwin`, the component set adds `core_detect 1.0.0`, which is compiled into the Intel slice of the shipped DMG but missing from its SBOM.
- *Fix:* run the command a second time with `--target x86_64-apple-darwin` and upload `quark-rust-x86_64.cdx.json` too. `--target all` would wrongly add Windows and Linux crates. The code report's line "x86_64 has the same dependency set" is off by this one crate.

**P2-3: The artifact zips get nested folders on all three legs.**
- *Scenario:* `upload-artifact` v4 uses the least common ancestor of all the path patterns as the root, whether or not they match. On macOS the DMG moves from the zip root to `universal-apple-darwin/release/bundle/dmg/Quark_0.1.0_universal.dmg`. On Linux the deb moves to `release/bundle/deb/…`, and on Windows to `release/bundle/{nsis,msi}/…`, because the unmatched `target/sbom` pattern still counts. Anyone or anything expecting the old flat layout (SPL-28's QA steps, a later release script) breaks or gets confused.
- *Fix:* write the SBOMs into the DMG folder, and make the macOS matrix's `artifacts` two patterns in that folder: `…/bundle/dmg/*.dmg` and `…/bundle/dmg/*.cdx.json`. Drop `target/sbom/*.cdx.json` from the shared step. Windows and Linux are then unchanged.

**P2-4: `npx @cyclonedx/cyclonedx-npm@7.0.1` has no integrity pin.**
- *Scenario:* the version is pinned, but npx resolves the tool's transitive dependencies fresh, from semver ranges, with no lockfile hash. A compromised transitive release would run in the release job, which has write access to the artifacts.
- *Fix:* add it to `frontend` devDependencies, so the lockfile gives it an integrity hash. `--omit dev` keeps it out of the SBOM. Run it with `npx --no-install cyclonedx-npm`. Without the fix, log it as a residual. The code worker raised this too.

**P2-5: The release notes say "Excel" but only `.xlsx` works.**
- *Scenario:* a user picks an `.xls` or a password-protected workbook. The file picker won't offer it, or the backend refuses it with "Password-protected or legacy (.xls) workbooks aren't supported" (`workbook/check.rs:47`).
- *Fix:* say "Excel (.xlsx)" in the intro, and add a Known limits line: ".xls and password-protected workbooks aren't supported; save as .xlsx or CSV".

**P2-6: Wording in the docs.**
- **(a) Release notes, logs.** "never the contents of your files" is true, but logs include file names, table names and folder paths (L63). Users deciding whether a log is safe to share should know. Say: "Logs list what Quark did, including file names, but never the data inside your files."
- **(b) Sandbox evaluation, entitlement count.** Option 2 says "four entitlements", but the table lists five plus the sandbox itself: `user-selected.read-only`, `bookmarks.app-scope`, `downloads.read-write`, `network.server` and `network.client`. Fix the count.
- **(c) Sandbox evaluation, containers.** "macOS treats each one as a new app with a new container" is overstated. The container is keyed by bundle ID. What changes is that its recorded code requirement (the cdhash, for ad-hoc) no longer matches, so macOS prompts for or blocks access to the existing container. Say "each update fails the container's recorded signature, so macOS may prompt for or block access to the user's data". The conclusion stays the same.

## Nits
- **N1.** The runtime-flag grep reads only the host slice (`codesign -dv` shows the native architecture). `codesign` signs every slice with the same options, and I confirmed `--arch x86_64` shows `adhoc,runtime` on a fixture, so the risk is low. One extra line closes it: `codesign -dv --arch x86_64 "$app" 2>&1 | grep -Eq 'flags=.*runtime'`.
- **N2.** In the macOS 15+ step, add "then confirm with **Open Anyway** and your password". The button in Settings only appears for about an hour after the blocked launch, so "try to open it once, then go to…" is right as written.

## Cleanup
- I deleted `target/debug/bundle`, which this review recreated, and the scratch fixtures, SBOMs and the scratch `cargo-cyclonedx` install.
- No mounted DMG is left.
- `src-tauri/Cargo.toml` is restored. `git status` is the same as at the start.
