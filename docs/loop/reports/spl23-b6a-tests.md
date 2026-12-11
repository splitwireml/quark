# SPL-23 b6a tests

Only `tests/test_ci_supply_chain.py` changed (appended). 11 new tests fail today; the self-checks and the lockfile-range guard pass.

**Gate list** (all from repo root, `uv run pytest -q tests/test_ci_supply_chain.py::<name>`):
- test_audit_job_pins_cargo_audit
- test_audit_job_runs_cargo_audit_denying_warnings
- test_cargo_audit_ignores_carry_reasons
- test_audit_job_runs_npm_audit_on_the_whole_tree
- test_audit_job_runs_pip_audit_against_the_lock
- test_package_json_has_no_floating_versions
- test_package_json_ranges_are_not_wider_than_the_lockfile (passes today; guards the code worker's `npm install`)
- test_svelte_is_a_runtime_dependency
- test_playwright_is_a_pinned_dev_dependency
- test_dockerfile_from_lines_are_pinned_by_digest
- test_dockerfile_pins_uv_version
- test_arrow_is_pinned_exactly
- test_ignore_reason_check_sees_bare_ids (self-check, passes)

**Findings / decisions**
- Playwright: `frontend/tests/live/harness.mjs:49` imports `process.env.PLAYWRIGHT_MODULE || "playwright"`. gate.sh and ci.yml install `playwright@1.56.1` outside `frontend` and set `PLAYWRIGHT_MODULE`. So the harness does NOT need it in `frontend` today. The brief makes it conditional on that; L64 says move it to devDependencies. I followed L64: test requires devDependencies `playwright` == `1.56.1` (exact, matches CI) with a lock entry and integrity. Orchestrator: drop that one test if L64 should yield to the brief; otherwise the code worker must also decide whether to keep or remove the out-of-tree install in CI/gate.sh (not tested).
- arrow is declared in `crates/quark-core/Cargo.toml:9` (`=58.4.0`), not the root `Cargo.toml`. The test scans root and `crates/*/Cargo.toml`, and also requires `Cargo.lock` to resolve arrow 58.4.1.
- "Range wider than the lockfile": existing `^` runtime deps are allowed. The test rejects latest, `*`, tags, open ranges and `>=`/`||`, and requires the lock version to match an exact spec or share the major of a `^`/`~` spec.
- Ignore reasons: a `# comment` on the same line or directly above, in the audit job's run text and in `.cargo/audit.toml` if present. The audit job needs `cargo audit ... --deny warnings` on one line.
- pip-audit: the audit job text must contain `pip-audit` and `uv export ... --frozen|--locked`.
- npm audit: must run in `frontend` (working-directory or `--prefix frontend`) and must not use `--omit=dev`/`--production`.
