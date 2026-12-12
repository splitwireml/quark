# SPL-27, macOS packaging without signing: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- ledger row L74, which is binding;
- SEC-13, SEC-14, SEC-16 and SEC-17 in `docs/security/threat-model.md`;
- `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, the workspace `Cargo.toml`, `frontend/package.json`;
- the `bundle` job in `.github/workflows/ci.yml`;
- `tests/test_ci_supply_chain.py`, for its style.

**Task:** write failing tests, using pytest in a new `tests/test_release_packaging.py` with PyYAML for CI. Change no production files. Add stubs only if a Rust seam is needed.
1. **Version:** `tauri.conf.json` has no `version` key. `frontend/package.json` `version` equals the workspace `Cargo.toml` `[workspace.package] version`.
2. **Bundle config:**
   - the targets include `dmg` and `app`;
   - `bundle.macOS.entitlements` points to an existing plist;
   - that plist has none of `com.apple.security.cs.allow-jit`, `allow-unsigned-executable-memory`, `disable-library-validation`, `allow-dyld-environment-variables` or `disable-executable-page-protection`;
   - `bundle.macOS.signingIdentity` is `"-"`;
   - `hardenedRuntime` is not set to false.
3. **CI, in the bundle job's macOS leg:**
   - a step runs `codesign -d --entitlements` and checks the hardened runtime flag on the built `.app`;
   - a step writes SBOMs with pinned tools, uploaded alongside the DMG.
4. **Data folder:** find where the app data folder is computed (`src-tauri` and `quark-core` `Dirs`). Add a Rust or pytest test that it derives from the identifier and not from the version. If one already exists, point to it.
5. **Release notes:** `docs/release-notes/0.1.0.md` exists. Its first heading names the same version as `Cargo.toml`.

**Gate list:** the pytest command, plus any cargo filter.

**Report** `docs/loop/reports/spl27-tests.md`.
