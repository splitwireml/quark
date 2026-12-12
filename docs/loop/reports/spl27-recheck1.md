# SPL-27 recheck round 1 (worker spl27-recheck1)

**Verdict: ship.** All six P2s and both nits from `spl27-review.md` are fixed as L75 rules. No P0, P1 or P2 is left. There are two new nits, and neither blocks.

**Gate:**
- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`: 79 passed.
- `docs/loop/gate.sh quick`: `GATE PASSED`.

## Findings from the review

**P2-1 is fixed.** I took the CI step's `run:` block verbatim from `ci.yml`, changed only the `app=` path, and ran it under `bash -e` from the repo root. Each fixture was a universal (arm64 + x86_64) `.app`, ad-hoc signed:

| Fixture | Exit | Fails at |
|---|---|---|
| runtime, empty entitlements | 0 | (passes) |
| runtime + `get-task-allow` | 1 | `check-entitlements.sh` |
| runtime + `cs.allow-jit` | 1 | `check-entitlements.sh` |
| runtime + `app-sandbox` | 1 | `check-entitlements.sh` |
| no runtime | 1 | runtime grep |
| unsigned | 1 | `--verify` |

`get-task-allow` now fails; in the review it exited 0. The new `codesign -dv --arch x86_64` line (N1) passed on the universal fixture.

**P2-2 is fixed.** CI runs `cargo cyclonedx` twice, once with `--target x86_64-apple-darwin`, and writes `quark-rust-aarch64.cdx.json` and `quark-rust-x86_64.cdx.json`.

**P2-3 is fixed.** The patterns for each leg:
- **macOS:** `bundle/dmg/*.dmg` and `bundle/dmg/*.cdx.json`. Their common folder is `bundle/dmg`, so the zip is flat.
- **Windows:** `nsis/*.exe` and `msi/*.msi`, the same as before.
- **Linux:** `deb/*.deb`, the same as before.

The upload step now uses only `${{ matrix.artifacts }}`, so the `target/sbom` pattern is gone. The `mkdir -p "$out"` is harmless, because the DMG step has already made the folder.

**P2-4 is fixed.**
- `@cyclonedx/cyclonedx-npm` is pinned exactly at `7.0.1` in `devDependencies`.
- The lockfile diff only adds lines. It adds 15 `node_modules/` entries, and each one has an `integrity` hash.
- I ran `npx --no-install cyclonedx-npm --omit dev` from `frontend/`. The SBOM has 44 components, svelte among them. No `@cyclonedx` package appears as a component, and neither does vite or typescript. `cyclonedx-npm` and `cyclonedx-library` appear only under `metadata.tools`.
- CI's `npm ci` runs before the SBOM step, so the binary is there under `--no-install`.

**P2-5, P2-6 and N2 are fixed.** The release notes say "Excel (.xlsx)" and add a Known limits line for `.xls` and password-protected workbooks. The logs line reads "including file names, but never the data inside your files". The macOS 15 step adds "Open Anyway and enter your password". The sandbox evaluation says "five entitlements" and gives the container-signature wording.

## What else changed since the review

I read the diffs to `ci.yml`, `package.json`, the lockfile, both docs and the tests. Nothing new reaches P2.

**Changes to existing tests.**
- The npx-pin rule now also accepts `npx --no-install `. That is safe: `--no-install` fails if the package isn't installed locally, and a separate test pins the exact version and checks the lockfile integrity.
- The SBOM-upload test now resolves `matrix.artifacts`.

Neither change weakens a test.

### Nits (new)

- **R-N1:** `check-entitlements.sh` passes when its file is missing or unreadable. `grep` exits 2, the `if` reads that as "no `<key>`", and the script exits 0. I confirmed this with a path that doesn't exist. It can't happen in CI today: under `bash -e`, the shell redirect creates the file, and if `codesign` fails, the step stops there. One extra line would close it: `[ -r "$1" ] || exit 1`, or test for grep exit code 2.
- **R-N2:** `app-sandbox-evaluation.md:23` has two "so"s in a row: "…every build has a new identity, so each update fails …, so macOS may prompt…". Cut the second one: "…recorded signature, and macOS may prompt…".

## Not checked

- The real universal release build and the artifact upload. Both need a `workflow_dispatch` run, as the review already recommended.
- Commit mode: `.github/scripts/check-entitlements.sh` is `-rwxr-xr-x` on disk. Make sure the commit records it as `100755`, or CI fails with "Permission denied".

## Cleanup

- I made the scratch fixtures under the session scratchpad and then deleted them.
- The npm SBOM went to scratch, not the repo.
- `git status` is the same as at the start, apart from this report.
