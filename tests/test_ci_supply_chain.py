"""CI supply chain checks (SPL-23 batch 1, SEC-1 and SEC-2).

YAML action-reference checks plus text and JSON checks over workflows and manifests.
"""

import json
import re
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
