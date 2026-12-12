# SPL-27, macOS packaging: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: ledger row L74, SEC-13, SEC-14, SEC-16 and SEC-17, and the reports `docs/loop/reports/spl27-tests.md` and `spl27-code.md`.

Check:
1. **Version:** with `version` removed from `tauri.conf.json`, does Tauri 2.12 really take the Cargo version into the bundle's `Info.plist` and the DMG file name? Show the evidence, from the debug bundle the code worker built if it's still there, or from the Tauri source.
2. **Signing:**
   - the entitlements file has no exceptions;
   - the ad-hoc signature has the hardened runtime, which shows as `flags=0x10002(adhoc,runtime)` or similar;
   - the CI step's check really fails if runtime is missing or an exception is added. Read its shell carefully: grep exit codes, quoting, the path to the `.app` in the universal target folder.
   - Does ad-hoc signing change anything for users? It does change the cdhash on every build: say what that means for Downloads permission prompts compared with unsigned.
3. **SBOM:**
   - the tools are pinned;
   - `cyclonedx-npm@7.0.1` really lists svelte;
   - the Rust SBOM covers the `quark` binary's dependencies;
   - both are uploaded with the DMG.
   - The bundle job only runs on `workflow_dispatch` or `main`: say whether the new steps can be checked locally by dry-running the commands.
4. **Release notes:** they're accurate (check every claim against the code), clear and user-facing, with no internal jargon. Is the unsigned-app instruction correct for macOS 15 and 26? Right-click → Open versus System Settings → Privacy & Security → Open Anyway.
5. **The App Sandbox evaluation:** correct, and its recommendation is sound.

**Gate:**
- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`.

**Report** `docs/loop/reports/spl27-review.md`: ranked findings, and a verdict: `ship` or `fix`.
