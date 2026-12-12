# SPL-27 failing tests (worker spl27-tests)

File: `tests/test_release_packaging.py` (pytest + PyYAML). No production files changed.

**Gate:** `uv run pytest tests/test_release_packaging.py -q`. No cargo filter: no Rust test added.

Today: 11 fail, 4 pass.

| Area | Test | Today |
|---|---|---|
| Version | `test_tauri_conf_has_no_version_of_its_own` | fails |
| Version | `test_frontend_version_equals_workspace_version` | passes (0.1.0 both); guards drift |
| Bundle | `test_bundle_targets_include_app_and_dmg` | passes; guard |
| Bundle | `test_entitlements_plist_exists` | fails |
| Bundle | `test_entitlements_plist_has_no_exception[x5]` | fail (no entitlements key) |
| Bundle | `test_app_is_ad_hoc_signed` | fails |
| Bundle | `test_hardened_runtime_is_not_disabled` | passes; guard |
| CI | `test_ci_checks_entitlements_and_hardened_runtime_of_the_built_app` | fails |
| CI | `test_ci_writes_sboms_with_pinned_tools_and_uploads_them_with_the_dmg` | fails |
| Data folder | `test_data_folder_comes_from_the_identifier_not_the_version` | passes; guard |
| Notes | `test_release_notes_first_heading_names_the_workspace_version` | fails |

## Notes for the code worker
- Entitlements path is read from `bundle.macOS.entitlements`, relative to `src-tauri/`.
- CI tests inspect only bundle-job steps that run on macOS (no `if`, or `if` naming macOS). Put the codesign and SBOM steps under `if: runner.os == 'macOS'`. The codesign step must mention `Quark.app`, run `codesign -d ... --entitlements`, and a `codesign -dv` that greps `runtime`.
- SBOM tools: Rust (`cargo cyclonedx`/`cargo sbom`/syft) and npm (`cyclonedx-npm`/`npm sbom`/syft). Any `cargo install` needs `--locked` and an exact `--version`; any `npx`/`npm install` needs `@x.y.z`. SBOM files upload in the DMG's upload step, or in a step with the same artifact `name`.
- Item 4: no Rust seam. `src-tauri/src/lib.rs` `start()` takes the folder from Tauri's `app_local_data_dir()`/`app_cache_dir()`, which derive from `identifier` (`ml.splitwire.quark`). No Rust test exists. The pytest guard pins the identifier and that `start()` uses no version. A true path test needs a Tauri runtime; SPL-28's QA covers it.
- Release notes: `docs/release-notes/0.1.0.md`, first heading must contain `0.1.0`.
