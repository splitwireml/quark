# SPL-27, macOS packaging without signing: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule (no local release builds), then:
- ledger row L74, which is binding;
- SEC-13, SEC-14, SEC-16 and SEC-17 in `docs/security/threat-model.md`;
- `docs/loop/reports/spl27-tests.md`.

**Task:** make the 11 red tests pass without weakening them.
1. **Version:** remove `version` from `tauri.conf.json`, so Tauri falls back to the Cargo package version. Check Tauri 2.12's documentation for this fallback. Keep `package.json` in step.
2. **Signing:** add `src-tauri/entitlements.plist` with no exceptions. Set `bundle.macOS.entitlements` and `signingIdentity: "-"`.
   - **Check that the app still works with the hardened runtime:** WKWebView, the DuckDB bundled build and the Downloads access. Run a **debug** bundle locally if it fits: `node frontend/node_modules/@tauri-apps/cli/tauri.js build --debug --bundles app` from the repo root. Then run `codesign -dv --entitlements :- <app>` and launch the app with `QUARK_SELF_TEST=1`. Report the result.
   - If the debug app needs an entitlement to run, stop and report it. Don't add it.
3. **CI, in the bundle job's macOS leg:**
   - add the `codesign` checks;
   - add SBOM steps, pinned (`cargo-cyclonedx` at a fixed version, or `cargo sbom`, and `npm sbom --sbom-format cyclonedx --omit dev`). Check whether the svelte omission from L66 still happens now that svelte is in dependencies;
   - upload the SBOMs with the DMG.
   Use SHA-pinned actions, like the rest of the file.
4. **Release notes:** write `docs/release-notes/0.1.0.md`. Keep it short and user-facing: what Quark does, what's in the first macOS build, known limits (unsigned: right-click → Open; the 256 MiB workbook text limit, which suggests CSV), and how to report problems. Use plain English with no internal jargon.
5. **SEC-13:** write `docs/security/app-sandbox-evaluation.md`, about a page. Cover what the App Sandbox would break or need (attach by path, user-selected file entitlements, security-scoped bookmarks for remembered sources, Downloads, DuckDB spill and cache folders, the loopback server), the options, and a recommendation. It's for Ali to decide.

**Gate:**
- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`;
- the debug bundle and self-test above, if disk allows. Check `df` first; you need about 10 GB free.

Before you finish, list every changed file from `git status --short`. Use literal paths for cleanup.

**Report** `docs/loop/reports/spl27-code.md`.
