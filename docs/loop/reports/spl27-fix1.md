# SPL-27 fix round 1 (worker spl27-fix1)

All of P2-1..P2-6 and N1, N2 fixed per L75.

- **P2-1:** new `.github/scripts/check-entitlements.sh` fails on any `<key>` in the entitlements XML. CI calls it; pytest runs the same script on tmp plists (get-task-allow, app-sandbox rejected; empty accepted). `test_entitlements_plist_is_empty` replaces nothing: the per-entitlement tests stay.
- **P2-2:** second `cargo cyclonedx --target x86_64-apple-darwin`; files `quark-rust-aarch64.cdx.json` and `quark-rust-x86_64.cdx.json`.
- **P2-3:** SBOMs written into `target/universal-apple-darwin/release/bundle/dmg/`; macOS matrix `artifacts` has `*.dmg` and `*.cdx.json`; shared upload step is back to `${{ matrix.artifacts }}`. Windows and Linux unchanged.
- **P2-4:** `@cyclonedx/cyclonedx-npm` 7.0.1 exact in `frontend` devDependencies, lockfile updated (integrity present). CI runs `npx --no-install cyclonedx-npm`. Checked: SBOM has svelte, no `@cyclonedx` component (only the generator metadata entry).
- **P2-5, P2-6, N2:** wording in `docs/release-notes/0.1.0.md` and `docs/security/app-sandbox-evaluation.md` (five entitlements; container-signature wording).
- **N1:** CI also runs `codesign -dv --arch x86_64` and checks the runtime flag.

## Test changes
- Added tests for each item above in `tests/test_release_packaging.py`.
- Two edits to existing tests, no weakening: the npx pin rule also accepts `npx --no-install` (the exact pin is enforced by the new devDependency/lockfile test); the SBOM-upload test resolves `${{ matrix.artifacts }}` to the macOS leg's globs.

## Gate
- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`: 79 passed
- `docs/loop/gate.sh quick`: GATE PASSED
- `npm --prefix frontend audit --audit-level=high`: 0 vulnerabilities
- Not run: the real universal CI bundle job (needs workflow_dispatch).

## Changed files
.github/workflows/ci.yml, .github/scripts/check-entitlements.sh (new), frontend/package.json, frontend/package-lock.json, tests/test_release_packaging.py, docs/release-notes/0.1.0.md, docs/security/app-sandbox-evaluation.md, docs/loop/reports/spl27-fix1.md.

## Cleanup
Scratch files `$TMPDIR/n.json` and `$TMPDIR/e.xml` deleted. Nothing else created.
