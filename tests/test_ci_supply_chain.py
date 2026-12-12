"""CI supply chain checks (SPL-23 batch 1, SEC-1 and SEC-2).

YAML action-reference checks plus text and JSON checks over workflows and manifests.
"""

import json
import re
import shutil
import subprocess
import tomllib
from pathlib import Path

import pytest
import yaml

ROOT = Path(__file__).resolve().parent.parent


def workflow_paths(root):
    directory = root / ".github" / "workflows"
    return sorted([*directory.glob("*.yml"), *directory.glob("*.yaml")])


WORKFLOWS = workflow_paths(ROOT)
PACKAGE_JSON = ROOT / "frontend" / "package.json"
PACKAGE_LOCK = ROOT / "frontend" / "package-lock.json"

PINNED_ACTION = re.compile(r"[\w.-]+/[\w.-]+(?:/[\w.-]+)*@[0-9a-fA-F]{40}")
PINNED_DOCKER = re.compile(r"docker://[^\s@]+@sha256:[0-9a-fA-F]{64}")
TOP_LEVEL_PERMISSIONS = re.compile(r"^permissions:", re.MULTILINE)
NPX_AUTO_YES = re.compile(r"\bnpx\b[^\n]*\s(?:--yes|-y)(?=\s|$)")
# A pinned fetch names an exact x.y.z version. Anything else (^, ~, a range, a bare major or none) floats.
# Applied to workflow lines and package.json script text only: a devDependency key is not a fetch.
FLOATING_TAURI_CLI = re.compile(r"@tauri-apps/cli(?:@(?!\d+\.\d+\.\d+(?:[\s\"'`]|$))|(?=[\s\"'`]|$))", re.MULTILINE)
TAURI_CLI = "@tauri-apps/cli"
EXACT_VERSION = re.compile(r"\d+\.\d+\.\d+")


def read(path):
    return path.read_text(encoding="utf-8")


def test_workflows_exist():
    assert WORKFLOWS, "no .github/workflows/*.yml or *.yaml files found"


@pytest.mark.parametrize("workflow", WORKFLOWS, ids=lambda p: p.name)
def test_every_action_is_pinned_to_a_full_sha(workflow):
    unpinned = []
    document = yaml.safe_load(read(workflow))
    for job_id, job in document.get("jobs", {}).items():
        locations = [(f"jobs.{job_id}", job)]
        locations.extend(
            (f"jobs.{job_id}.steps[{index}]", step)
            for index, step in enumerate(job.get("steps", []))
        )
        for location, entry in locations:
            if "uses" not in entry:
                continue
            ref = entry["uses"]
            if not isinstance(ref, str) or not (
                PINNED_ACTION.fullmatch(ref) or PINNED_DOCKER.fullmatch(ref)
            ):
                unpinned.append(f"{workflow.name}:{location}: {ref!r}")
    assert not unpinned, (
        "actions not pinned to a 40-character SHA or Docker SHA-256 digest "
        "(local actions and unsupported uses forms are rejected):\n" + "\n".join(unpinned)
    )


@pytest.mark.parametrize("step", [
    "- uses: actions/checkout@v4",
    "- {uses: actions/checkout@v4}",
    "- uses: ./.github/actions/probe",
    "- uses: docker://alpine:latest",
    "- uses: docker://alpine@sha256:" + "a" * 63,
    "- uses: checkout@" + "a" * 40,
    '- "uses": actions/checkout@v4',
    '- "us\\u0065s": actions/checkout@v4',
    "- ? uses\n  : actions/checkout@v4",
    "- uses: |\n    actions/checkout@v4",
])
def test_action_guard_rejects_bypasses(tmp_path, step):
    workflow = tmp_path / "probe.yml"
    workflow.write_text("jobs:\n  probe:\n    steps:\n" + "\n".join(
        "      " + line for line in step.splitlines()
    ), encoding="utf-8")
    with pytest.raises(AssertionError, match="actions not pinned"):
        test_every_action_is_pinned_to_a_full_sha(workflow)


@pytest.mark.parametrize("ref", [
    "actions/checkout@" + "a" * 40,
    "owner/repo/path@" + "b" * 40,
    "docker://alpine@sha256:" + "a" * 64,
])
def test_action_guard_accepts_immutable_refs(tmp_path, ref):
    workflow = tmp_path / "probe.yml"
    workflow.write_text(f"jobs:\n  probe:\n    steps:\n      - uses: {ref}\n", encoding="utf-8")
    test_every_action_is_pinned_to_a_full_sha(workflow)


@pytest.mark.parametrize("ref, accepted", [
    ("owner/repo/.github/workflows/build.yml@" + "a" * 40, True),
    ("owner/repo/.github/workflows/build.yml@main", False),
    ("./.github/workflows/build.yml", False),
    ("null", False),
])
def test_action_guard_checks_reusable_jobs(tmp_path, ref, accepted):
    workflow = tmp_path / "probe.yml"
    workflow.write_text(f"jobs:\n  probe:\n    uses: {ref}\n", encoding="utf-8")
    if accepted:
        test_every_action_is_pinned_to_a_full_sha(workflow)
    else:
        with pytest.raises(AssertionError, match="actions not pinned"):
            test_every_action_is_pinned_to_a_full_sha(workflow)


def test_action_guard_ignores_run_block_contents(tmp_path):
    workflow = tmp_path / "probe.yml"
    workflow.write_text(
        "jobs:\n  probe:\n    steps:\n"
        "      - uses: actions/checkout@" + "a" * 40 + "\n"
        '      - run: |\n          echo "uses: actions/checkout@v4"\n',
        encoding="utf-8",
    )
    test_every_action_is_pinned_to_a_full_sha(workflow)


def test_yaml_extension_cannot_bypass_action_guard(tmp_path):
    directory = tmp_path / ".github" / "workflows"
    directory.mkdir(parents=True)
    yml = directory / "ci.yml"
    yml.write_text("jobs:\n  probe:\n    steps:\n      - uses: actions/checkout@" + "a" * 40, encoding="utf-8")
    yaml = directory / "probe.yaml"
    yaml.write_text("jobs:\n  probe:\n    steps:\n      - uses: actions/checkout@v4", encoding="utf-8")
    assert workflow_paths(tmp_path) == sorted([yml, yaml])
    with pytest.raises(AssertionError, match="probe.yaml"):
        for workflow in workflow_paths(tmp_path):
            test_every_action_is_pinned_to_a_full_sha(workflow)


@pytest.mark.parametrize("workflow", WORKFLOWS, ids=lambda p: p.name)
def test_workflow_sets_top_level_permissions(workflow):
    assert TOP_LEVEL_PERMISSIONS.search(read(workflow)), (
        f"{workflow.name} has no top-level `permissions:` key, so GITHUB_TOKEN gets the repository default"
    )


@pytest.mark.parametrize("path", [*WORKFLOWS, PACKAGE_JSON], ids=lambda p: p.name)
def test_no_npx_auto_yes(path):
    hits = [
        f"{path.name}:{line_no}: {line.strip()}"
        for line_no, line in enumerate(read(path).splitlines(), start=1)
        if NPX_AUTO_YES.search(line)
    ]
    assert not hits, "npx installs without asking (--yes / -y):\n" + "\n".join(hits)


def floating_tauri_cli_in_manifest(path):
    manifest = json.loads(read(path))
    hits = []
    for section in ("dependencies", "devDependencies"):
        version = manifest.get(section, {}).get(TAURI_CLI)
        if version is not None and not EXACT_VERSION.fullmatch(version):
            hits.append(f"{path.name}: {section}[{TAURI_CLI!r}] = {version!r}")
    for name, script in manifest.get("scripts", {}).items():
        if FLOATING_TAURI_CLI.search(script):
            hits.append(f"{path.name}: scripts.{name}: {script}")
    return hits


@pytest.mark.parametrize("path", [*WORKFLOWS, PACKAGE_JSON], ids=lambda p: p.name)
def test_no_floating_tauri_cli_fetch(path):
    if path == PACKAGE_JSON:
        hits = floating_tauri_cli_in_manifest(path)
    else:
        hits = [
            f"{path.name}:{line_no}: {line.strip()}"
            for line_no, line in enumerate(read(path).splitlines(), start=1)
            if FLOATING_TAURI_CLI.search(line)
        ]
    assert not hits, "@tauri-apps/cli is fetched without an exact version:\n" + "\n".join(hits)


def test_tauri_cli_is_in_lockfile_with_integrity():
    assert PACKAGE_LOCK.exists(), "frontend/package-lock.json is missing"
    packages = json.loads(read(PACKAGE_LOCK)).get("packages", {})
    entry = packages.get("node_modules/@tauri-apps/cli")
    assert entry is not None, "frontend/package-lock.json has no node_modules/@tauri-apps/cli entry"
    assert entry.get("integrity"), "node_modules/@tauri-apps/cli in frontend/package-lock.json has no integrity hash"


# ---- SPL-23 batch 6a: audit job, floating versions, Docker pins, arrow pin (SEC-10, SEC-11, SEC-12) ----

CI_YML = ROOT / ".github" / "workflows" / "ci.yml"


def test_live_job_runs_null_fractions_on_webkit():
    jobs = yaml.safe_load(read(CI_YML))["jobs"]
    assert any(
        "test:null-fractions-browser" in step.get("run", "")
        and step.get("env", {}).get("QUARK_LIVE_BROWSER") == "webkit"
        for step in jobs["live"]["steps"]
    ), "live job must run test:null-fractions-browser with QUARK_LIVE_BROWSER: webkit"


@pytest.mark.parametrize("removed", ["step", "env"])
def test_null_fractions_guard_rejects_missing_step_or_env(monkeypatch, removed):
    original_read = read
    document = yaml.safe_load(read(CI_YML))
    steps = document["jobs"]["live"]["steps"]
    step = next(step for step in steps if "test:null-fractions-browser" in step.get("run", ""))
    if removed == "step":
        steps.remove(step)
    else:
        del step["env"]["QUARK_LIVE_BROWSER"]
    monkeypatch.setitem(globals(), "read", lambda path: (
        yaml.safe_dump(document) if path == CI_YML else original_read(path)
    ))
    with pytest.raises(AssertionError, match="live job must run"):
        test_live_job_runs_null_fractions_on_webkit()


def test_width_ratios_run_only_on_macos_core():
    # One step runs every SPL-13, SPL-21, SPL-22 and SPL-24 width case (`*_the_same_at_8_and_52_columns`, L88).
    jobs = yaml.safe_load(read(CI_YML))["jobs"]
    steps = [step for step in jobs["core"]["steps"]
             if step.get("env", {}).get("QUARK_PERF_WIDTH") == "ratio"]
    assert len(steps) == 1
    step = steps[0]
    assert step.get("if") == "runner.os == 'macOS'"
    assert step["run"] == (
        "cargo test -p quark-core --locked --test perf_acceptance "
        "the_same_at_8_and_52_columns "
        "-- --nocapture --test-threads 1"
    )
    cases = [
        name
        for path in (ROOT / "crates/quark-core/tests/perf_acceptance").glob("*.rs")
        for name in re.findall(r"(?m)^fn (\w*the_same_at_8_and_52_columns)\(", read(path))
    ]
    assert len(cases) >= 11, f"CI filter must match all eleven width cases; found {cases}"


@pytest.mark.parametrize("renamed", ["cell_edits.rs", "all"])
def test_width_ratio_guard_rejects_unmatched_cases(monkeypatch, renamed):
    original_read = read

    def renamed_cases(path):
        text = original_read(path)
        if path.parent.name == "perf_acceptance" and (renamed == "all" or path.name == renamed):
            return text.replace("the_same_at_8_and_52_columns", "renamed_width_case")
        return text

    monkeypatch.setitem(globals(), "read", renamed_cases)
    with pytest.raises(AssertionError, match="width cases"):
        test_width_ratios_run_only_on_macos_core()


DOCKERFILE = ROOT / "Dockerfile"
AUDIT_TOML = ROOT / ".cargo" / "audit.toml"
ARROW_VERSION = "=58.4.1"
PLAYWRIGHT_VERSION = "1.56.1"  # the version CI and docs/loop/gate.sh install today
RUSTSEC_ID = re.compile(r"RUSTSEC-\d{4}-\d{4}")
CARGO_AUDIT_INSTALL = re.compile(r"cargo install\b(?=[^\n]*\bcargo-audit\b)(?=[^\n]*--version[ =]\d+\.\d+\.\d+)(?=[^\n]*--locked)")
# Accepted shapes: exact x.y.z, ^x.y.z, ~x.y.z. Everything else (latest, *, x, >=, ||, ranges, tags, empty) floats.
BOUNDED_SPEC = re.compile(r"[\^~]?\d+\.\d+\.\d+")
DEP_SECTIONS = ("dependencies", "devDependencies", "optionalDependencies", "peerDependencies")


def audit_run_lines():
    """Every line of every run step in ci.yml's `audit` job, with the job's presence asserted."""
    jobs = yaml.safe_load(read(CI_YML)).get("jobs", {})
    assert "audit" in jobs, "ci.yml has no `audit` job"
    lines = []
    for step in jobs["audit"].get("steps", []):
        lines.extend(str(step.get("run", "")).splitlines())
    return lines


def ignores_without_reason(lines):
    """RUSTSEC ids on lines that carry no `# reason` comment, with none on the line above either."""
    bare = []
    for index, line in enumerate(lines):
        for rule_id in RUSTSEC_ID.findall(line.split("#", 1)[0]):
            above = lines[index - 1].strip() if index else ""
            if "#" not in line and not above.startswith("#"):
                bare.append(rule_id)
    return bare


def test_audit_job_pins_cargo_audit():
    text = "\n".join(audit_run_lines())
    assert CARGO_AUDIT_INSTALL.search(text), (
        "audit job must run `cargo install cargo-audit --version X.Y.Z --locked`"
    )


def test_audit_job_runs_cargo_audit_denying_warnings():
    text = "\n".join(audit_run_lines())
    assert re.search(r"\bcargo audit\b[^\n]*--deny[ =]warnings", text), (
        "audit job must run `cargo audit --deny warnings`"
    )


def test_cargo_audit_ignores_carry_reasons():
    lines = audit_run_lines()
    if AUDIT_TOML.exists():
        lines += read(AUDIT_TOML).splitlines()
    bare = ignores_without_reason(lines)
    assert not bare, f"ignored advisories with no reason comment: {bare}"


@pytest.mark.parametrize("text, expected", [
    ("cargo audit --ignore RUSTSEC-2026-0001 # not reachable: no extract", []),
    ("# not reachable\ncargo audit --ignore RUSTSEC-2026-0001", []),
    ("cargo audit --ignore RUSTSEC-2026-0001", ["RUSTSEC-2026-0001"]),
    ("ignore = [\n  # reason\n  \"RUSTSEC-2026-0001\",\n  \"RUSTSEC-2026-0002\",\n]", ["RUSTSEC-2026-0002"]),
])
def test_ignore_reason_check_sees_bare_ids(text, expected):
    assert ignores_without_reason(text.splitlines()) == expected


def test_audit_job_runs_npm_audit_on_the_whole_tree():
    jobs = yaml.safe_load(read(CI_YML)).get("jobs", {})
    assert "audit" in jobs, "ci.yml has no `audit` job"
    job = jobs["audit"]
    default_dir = job.get("defaults", {}).get("run", {}).get("working-directory")
    found = []
    for step in job.get("steps", []):
        run = str(step.get("run", ""))
        if re.search(r"\bnpm audit\b[^\n]*--audit-level[ =]high", run):
            directory = step.get("working-directory", default_dir)
            found.append((directory, run))
    assert found, "audit job must run `npm audit --audit-level=high`"
    for directory, run in found:
        assert directory == "frontend" or re.search(r"--prefix[ =]frontend", run), (
            "npm audit must run in frontend"
        )
        # SEC-11: svelte's runtime ships, and --omit=dev would hide it while it sat in devDependencies.
        assert "--omit=dev" not in run and "--omit dev" not in run and "--production" not in run


def test_audit_job_runs_pip_audit_against_the_lock():
    text = "\n".join(audit_run_lines())
    assert "pip-audit" in text, "audit job must run pip-audit"
    assert re.search(r"uv export\b[^\n]*--(?:frozen|locked)", text), (
        "pip-audit must read requirements exported from uv.lock (`uv export --frozen`)"
    )


def manifest():
    return json.loads(read(PACKAGE_JSON))


def test_package_json_has_no_floating_versions():
    hits = [
        f"{section}[{name!r}] = {spec!r}"
        for section in DEP_SECTIONS
        for name, spec in manifest().get(section, {}).items()
        if not BOUNDED_SPEC.fullmatch(spec)
    ]
    assert not hits, "versions that float (latest, *, tags, open ranges):\n" + "\n".join(hits)


def test_package_json_ranges_are_not_wider_than_the_lockfile():
    packages = json.loads(read(PACKAGE_LOCK))["packages"]
    hits = []
    for section in DEP_SECTIONS:
        for name, spec in manifest().get(section, {}).items():
            locked = packages.get(f"node_modules/{name}", {}).get("version")
            if locked is None:
                hits.append(f"{name}: {spec} has no lockfile entry")
            elif BOUNDED_SPEC.fullmatch(spec) and spec[0].isdigit() and spec != locked:
                hits.append(f"{name}: exact {spec} but the lockfile has {locked}")
            elif BOUNDED_SPEC.fullmatch(spec) and spec[0] in "^~" and spec[1:].split(".")[0] != locked.split(".")[0]:
                hits.append(f"{name}: {spec} but the lockfile has {locked} (other major)")
    assert not hits, "\n".join(hits)


def test_svelte_is_a_runtime_dependency():
    data = manifest()
    assert "svelte" in data.get("dependencies", {}), "svelte ships in the bundle, so it belongs in dependencies"
    assert "svelte" not in data.get("devDependencies", {})


def test_playwright_is_a_pinned_dev_dependency():
    # Finding: tests/live/harness.mjs does `import(process.env.PLAYWRIGHT_MODULE || "playwright")` and both
    # gate.sh and ci.yml install playwright@1.56.1 OUTSIDE frontend, so the harness doesn't need it in
    # frontend today. This test follows ledger L64 (binding), which puts it in devDependencies.
    assert manifest().get("devDependencies", {}).get("playwright") == PLAYWRIGHT_VERSION
    entry = json.loads(read(PACKAGE_LOCK))["packages"].get("node_modules/playwright", {})
    assert entry.get("version") == PLAYWRIGHT_VERSION and entry.get("integrity")


def test_dockerfile_from_lines_are_pinned_by_digest():
    froms = [l for l in read(DOCKERFILE).splitlines() if re.match(r"\s*FROM\s", l, re.IGNORECASE)]
    assert froms, "Dockerfile has no FROM lines"
    unpinned = [l for l in froms if not re.search(r"@sha256:[0-9a-fA-F]{64}", l)]
    assert not unpinned, "FROM lines without an @sha256 digest:\n" + "\n".join(unpinned)


def test_dockerfile_pins_uv_version():
    installs = [l for l in read(DOCKERFILE).splitlines() if re.search(r"pip install\b[^\n]*\buv\b", l)]
    assert installs, "Dockerfile no longer installs uv with pip; update this test"
    assert all(re.search(r"\buv==\d+\.\d+\.\d+", l) for l in installs), (
        "pip install uv must name a version (uv==X.Y.Z):\n" + "\n".join(installs)
    )


def test_arrow_is_pinned_exactly():
    pins = {}
    for path in [ROOT / "Cargo.toml", *sorted((ROOT / "crates").glob("*/Cargo.toml"))]:
        match = re.search(r'^arrow\s*=\s*\{[^}]*version\s*=\s*"([^"]+)"', read(path), re.MULTILINE)
        if match:
            pins[path.relative_to(ROOT).as_posix()] = match.group(1)
    assert pins, "no Cargo.toml declares arrow"
    assert all(v == ARROW_VERSION for v in pins.values()), f"arrow must be {ARROW_VERSION}: {pins}"
    lock = read(ROOT / "Cargo.lock")
    assert re.search(r'name = "arrow"\nversion = "58\.4\.1"', lock), "Cargo.lock must resolve arrow to 58.4.1"


B6B_IDS = [f"RUSTSEC-2026-{n}" for n in ("0436", "0628", "0367", "0368", "0369", "0429", "0545", "0546", "0547", "0548")]
CORE_CARGO = ROOT / "crates" / "quark-core" / "Cargo.toml"


def dep_version(name):
    """The version string of a quark-core dependency, `=` and range operators stripped; None if absent."""
    text = read(CORE_CARGO)
    match = re.search(rf'^{re.escape(name)}\s*=\s*(?:"([^"]+)"|\{{[^}}]*version\s*=\s*"([^"]+)")', text, re.MULTILINE)
    assert match, f"{name} is not declared in {CORE_CARGO.name}"
    return match.group(1) or match.group(2)


def version_tuple(spec):
    return tuple(int(p) for p in re.search(r"\d+(?:\.\d+)*", spec).group(0).split("."))


def test_cargo_audit_no_longer_ignores_the_calamine_and_zip_advisories():
    # L67: an ID may stay only for zip 6.0.0, libduckdb-sys's build dependency, marked on its line.
    lines = read(ROOT / ".cargo" / "audit.toml").splitlines()
    still = [i for i in B6B_IDS for line in lines if i in line and "build-only: libduckdb-sys" not in line]
    assert not still, f"fixed by calamine 0.39 / zip 9.0.5, drop from audit.toml: {still}"


@pytest.mark.parametrize(
    "name,minimum",
    [("calamine", (0, 39)), ("rust_xlsxwriter", (0, 105)), ("zip", (9, 0, 5))],  # zip: RUSTSEC-2026-0548 patched >= 9.0.5
)
def test_core_dependency_is_at_the_fixed_version(name, minimum):
    spec = dep_version(name)
    got = version_tuple(spec)
    assert got[: len(minimum)] >= minimum, f"{name} {spec} is below {minimum}"


def test_quick_xml_stays_pinned_exactly():
    # The SEC-3 preflight must parse exactly as calamine does, so quick-xml keeps its `=` pin.
    assert dep_version("quick-xml").startswith("="), f"quick-xml must be pinned with =, got {dep_version('quick-xml')}"


# Review P2-a (b6b): audit.toml ignores the zip advisories for every zip, so the lockfile keeps
# L67's exception narrow: zip 6.0.0 only as libduckdb-sys's build dependency, any other zip patched.
ZIP_BUILD_ONLY = "6.0.0"


def zip_problems(lock):
    """What in a Cargo.lock text breaks L67: a zip other than 6.0.0 below 9.0.5, or 6.0.0 needed by a crate other than libduckdb-sys."""
    packages = tomllib.loads(lock)["package"]
    versions = [p["version"] for p in packages if p["name"] == "zip"]
    problems = [f"zip {v} is below 9.0.5" for v in versions if v != ZIP_BUILD_ONLY and version_tuple(v) < (9, 0, 5)]
    # Cargo writes a bare "zip" while one zip is locked, "zip <version>" once there are more.
    names = {f"zip {ZIP_BUILD_ONLY}"} | ({"zip"} if versions == [ZIP_BUILD_ONLY] else set())
    users = sorted(p["name"] for p in packages if names & set(p.get("dependencies", [])))
    problems += [f"{user} needs zip {ZIP_BUILD_ONLY}" for user in users if user != "libduckdb-sys"]
    return problems


def test_cargo_lock_keeps_zip_6_build_only():
    assert zip_problems(read(ROOT / "Cargo.lock")) == []


LOCK_ZIP = """
[[package]]
name = "{name}"
version = "1.0.0"
dependencies = [{deps}]

[[package]]
name = "zip"
version = "{zip}"
"""


@pytest.mark.parametrize(
    "zip,name,deps,expected",
    [
        ("6.0.0", "libduckdb-sys", '"zip"', []),
        ("9.0.5", "calamine", '"zip"', []),
        ("8.2.0", "calamine", '"zip"', ["zip 8.2.0 is below 9.0.5"]),
        ("6.0.0", "calamine", '"zip"', ["calamine needs zip 6.0.0"]),
        ("6.0.0", "calamine", '"zip 6.0.0"', ["calamine needs zip 6.0.0"]),
    ],
)
def test_zip_lock_check_sees_unpatched_and_runtime_zips(zip, name, deps, expected):
    assert zip_problems(LOCK_ZIP.format(zip=zip, name=name, deps=deps)) == expected


def test_zip_6_is_not_in_the_runtime_graph():
    cargo = shutil.which("cargo")
    if not cargo:
        pytest.skip("cargo is not installed")
    args = [cargo, "tree", "--locked", "--offline", "-e", "normal", "--target", "all", "-i", f"zip@{ZIP_BUILD_ONLY}"]
    tree = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    if tree.returncode != 0:
        # The python CI job fetches no crates; the core job runs this after building.
        pytest.skip(f"cargo tree cannot resolve offline: {tree.stderr.strip()[:200]}")
    assert tree.stdout.strip() == "", f"zip {ZIP_BUILD_ONLY} reaches the runtime:\n{tree.stdout}"
