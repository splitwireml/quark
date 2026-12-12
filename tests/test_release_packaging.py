"""SPL-27 release packaging checks (ledger L74): version, bundle config, CI bundle job, data folder."""

import json
import plistlib
import re
import subprocess
import tomllib
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent
CHECK_ENTITLEMENTS = ROOT / ".github" / "scripts" / "check-entitlements.sh"
TAURI_DIR = ROOT / "src-tauri"
TAURI_CONF = TAURI_DIR / "tauri.conf.json"
CI = ROOT / ".github" / "workflows" / "ci.yml"
IDENTIFIER = "ml.splitwire.quark"

FORBIDDEN_ENTITLEMENTS = [
    "com.apple.security.cs.allow-jit",
    "com.apple.security.cs.allow-unsigned-executable-memory",
    "com.apple.security.cs.disable-library-validation",
    "com.apple.security.cs.allow-dyld-environment-variables",
    "com.apple.security.cs.disable-executable-page-protection",
]


def tauri_conf():
    return json.loads(TAURI_CONF.read_text(encoding="utf-8"))


def workspace_version():
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    return cargo["workspace"]["package"]["version"]


def macos_bundle_config():
    return tauri_conf().get("bundle", {}).get("macOS", {})


def entitlements_path():
    value = macos_bundle_config().get("entitlements")
    assert value, "bundle.macOS.entitlements is not set"
    return TAURI_DIR / value


def macos_leg_steps():
    """Steps of the bundle job that run on macOS (no `if`, or an `if` that names macOS)."""
    steps = yaml.safe_load(CI.read_text(encoding="utf-8"))["jobs"]["bundle"]["steps"]
    return [s for s in steps if "macOS" in str(s.get("if", "macOS"))]


def macos_run_steps():
    return [(s, str(s["run"])) for s in macos_leg_steps() if "run" in s]


# 1. Version: one source


def test_tauri_conf_has_no_version_of_its_own():
    assert "version" not in tauri_conf()


def test_frontend_version_equals_workspace_version():
    package = json.loads((ROOT / "frontend" / "package.json").read_text(encoding="utf-8"))
    assert package["version"] == workspace_version()


# 2. Bundle config


def test_bundle_targets_include_app_and_dmg():
    targets = tauri_conf()["bundle"]["targets"]
    assert {"app", "dmg"} <= set(targets)


def test_entitlements_plist_exists():
    path = entitlements_path()
    assert path.is_file(), f"{path} does not exist"
    plistlib.loads(path.read_bytes())


@pytest.mark.parametrize("entitlement", FORBIDDEN_ENTITLEMENTS)
def test_entitlements_plist_has_no_exception(entitlement):
    entitlements = plistlib.loads(entitlements_path().read_bytes())
    assert entitlement not in entitlements


def test_entitlements_plist_is_empty():
    assert plistlib.loads(entitlements_path().read_bytes()) == {}


def run_entitlement_check(tmp_path, entitlements):
    path = tmp_path / "entitlements.plist"
    path.write_bytes(plistlib.dumps(entitlements))
    return subprocess.run(["sh", str(CHECK_ENTITLEMENTS), str(path)], capture_output=True, text=True)


def test_ci_entitlement_check_rejects_get_task_allow(tmp_path):
    assert run_entitlement_check(tmp_path, {"com.apple.security.get-task-allow": True}).returncode != 0


def test_ci_entitlement_check_rejects_a_sandbox_entitlement(tmp_path):
    assert run_entitlement_check(tmp_path, {"com.apple.security.app-sandbox": True}).returncode != 0


def test_ci_entitlement_check_accepts_empty_entitlements(tmp_path):
    assert run_entitlement_check(tmp_path, {}).returncode == 0
    empty = tmp_path / "none.xml"
    empty.write_text("")
    assert subprocess.run(["sh", str(CHECK_ENTITLEMENTS), str(empty)]).returncode == 0


def test_ci_entitlement_check_fails_closed_when_the_file_is_missing(tmp_path):
    missing = tmp_path / "missing.plist"
    assert subprocess.run(["sh", str(CHECK_ENTITLEMENTS), str(missing)], capture_output=True).returncode != 0


def test_ci_runs_the_entitlement_check_script():
    assert any("check-entitlements.sh" in run for _, run in macos_run_steps())


def test_ci_checks_the_x86_64_slice_for_the_runtime_flag():
    assert any(re.search(r"codesign -dv --arch x86_64", r) for _, r in macos_run_steps())


def test_ci_writes_rust_sboms_for_both_architectures():
    runs = "\n".join(run for _, run in macos_run_steps())
    assert "--target x86_64-apple-darwin" in runs
    assert "quark-rust-x86_64.cdx.json" in runs and "quark-rust-aarch64.cdx.json" in runs


def test_sboms_upload_from_the_dmg_folder_and_other_legs_stay_flat():
    include = yaml.safe_load(CI.read_text(encoding="utf-8"))["jobs"]["bundle"]["strategy"]["matrix"]["include"]
    by_key = {leg["key"]: leg for leg in include}
    mac = by_key["universal-apple-darwin"]["artifacts"].split()
    assert mac == [f"target/universal-apple-darwin/release/bundle/dmg/{g}" for g in ("*.dmg", "*.cdx.json")]
    assert "cdx" not in by_key["windows-latest"]["artifacts"] + by_key["ubuntu-22.04"]["artifacts"]
    upload = [s for s in yaml.safe_load(CI.read_text(encoding="utf-8"))["jobs"]["bundle"]["steps"]
              if str(s.get("uses", "")).startswith("actions/upload-artifact")][0]
    assert str(upload["with"]["path"]).strip() == "${{ matrix.artifacts }}"


def test_cyclonedx_npm_is_a_locked_exact_devdependency_run_without_install():
    package = json.loads((ROOT / "frontend" / "package.json").read_text(encoding="utf-8"))
    assert package["devDependencies"]["@cyclonedx/cyclonedx-npm"] == "7.0.1"
    lock = json.loads((ROOT / "frontend" / "package-lock.json").read_text(encoding="utf-8"))
    assert lock["packages"]["node_modules/@cyclonedx/cyclonedx-npm"]["integrity"]
    runs = "\n".join(run for _, run in macos_run_steps())
    assert "npx --no-install cyclonedx-npm" in runs


def test_app_is_ad_hoc_signed():
    assert macos_bundle_config().get("signingIdentity") == "-"


def test_hardened_runtime_is_not_disabled():
    assert macos_bundle_config().get("hardenedRuntime", True) is not False


# 3. CI bundle job, macOS leg


def test_ci_checks_entitlements_and_hardened_runtime_of_the_built_app():
    runs = [run for _, run in macos_run_steps()]
    assert any(re.search(r"codesign\s+-d\b[^\n]*--entitlements", r) for r in runs), (
        "no macOS step runs `codesign -d --entitlements`"
    )
    assert any(re.search(r"codesign\s+-d[a-z]*v[^\n]*", r) and "runtime" in r for r in runs), (
        "no macOS step runs `codesign -dv` and checks the runtime flag"
    )
    assert any("Quark.app" in r for r in runs), "the codesign step does not name Quark.app"


def test_ci_writes_sboms_with_pinned_tools_and_uploads_them_with_the_dmg():
    runs = "\n".join(run for _, run in macos_run_steps())
    assert re.search(r"cargo[ -]cyclonedx|cargo[ -]sbom|cargo[ -]auditable|syft", runs), "no Rust SBOM tool"
    assert re.search(r"cyclonedx-npm|@cyclonedx/|npm sbom|syft", runs), "no npm SBOM tool"
    # pinned: any `cargo install` or `npx` in an SBOM step names an exact version
    for step, run in macos_run_steps():
        if not re.search(r"cyclonedx|sbom|syft", run, re.I):
            continue
        for line in run.splitlines():
            if re.search(r"cargo install\b", line):
                assert re.search(r"--version\s+=?\d+\.\d+\.\d+|@\d+\.\d+\.\d+", line) and "--locked" in line, line
            if re.search(r"\bnpx\b|npm (?:install|i)\b", line):
                # an exact version, or `--no-install` (the exact devDependency in the lockfile, tested below)
                assert re.search(r"@\d+\.\d+\.\d+(?:\s|$)|npx --no-install ", line), line
    uploads = [s for s in macos_leg_steps() if str(s.get("uses", "")).startswith("actions/upload-artifact")]
    sbom_path = re.compile(r"sbom|cyclonedx|\.cdx|\.spdx", re.I)
    # the macOS leg's `${{ matrix.artifacts }}` is the DMG folder globs (L75)
    mac_artifacts = next(
        leg["artifacts"] for leg in yaml.safe_load(CI.read_text(encoding="utf-8"))["jobs"]["bundle"]["strategy"]["matrix"]["include"]
        if leg["key"] == "universal-apple-darwin"
    )
    sbom_uploads = [
        s for s in uploads
        if sbom_path.search(str(s["with"].get("path", "")).replace("${{ matrix.artifacts }}", mac_artifacts))
    ]
    assert sbom_uploads, "SBOMs are not uploaded"

    def has_dmg(step):
        path = str(step["with"].get("path", ""))
        return ".dmg" in path or "matrix.artifacts" in path

    # alongside the DMG: the same upload step, or another step uploading into the same artifact name
    assert any(
        has_dmg(s) or any(has_dmg(o) and o["with"].get("name") == s["with"].get("name") for o in uploads)
        for s in sbom_uploads
    ), "SBOMs are not uploaded alongside the DMG"


# 4. Data folder derives from the identifier, not the version


def test_data_folder_comes_from_the_identifier_not_the_version():
    # Tauri's path resolver builds app_local_data_dir and app_cache_dir from `identifier`.
    assert tauri_conf()["identifier"] == IDENTIFIER
    source = (TAURI_DIR / "src" / "lib.rs").read_text(encoding="utf-8")
    start = source[source.index("fn start("):]
    start = start[: start.index("\nfn ", 1)]
    assert "app_local_data_dir()" in start and "app_cache_dir()" in start
    assert not re.search(r"CARGO_PKG_VERSION|env!\(|version", start), "data folder must not use the version"


# 5. Release notes


def test_release_notes_first_heading_names_the_workspace_version():
    notes = ROOT / "docs" / "release-notes" / f"{workspace_version()}.md"
    assert notes.is_file(), f"{notes} does not exist"
    heading = next(l for l in notes.read_text(encoding="utf-8").splitlines() if l.startswith("#"))
    assert workspace_version() in heading
