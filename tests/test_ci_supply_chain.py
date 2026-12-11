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
