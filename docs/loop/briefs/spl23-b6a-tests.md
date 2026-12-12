# SPL-23 batch 6a, dependencies and audit: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then SEC-10, SEC-11 and SEC-12 in `docs/security/threat-model.md` and ledger row L64, which is binding.

**Task:** write failing tests in `tests/test_ci_supply_chain.py`, using its existing PyYAML style; change no production files.
1. `ci.yml` has an `audit` job that:
   - installs cargo-audit at a pinned version (`--version X --locked`);
   - runs `cargo audit` with `--deny warnings` and any `--ignore` IDs, each with a reason comment or a `.cargo/audit.toml` entry with a reason;
   - runs `npm audit --audit-level=high` in `frontend`;
   - runs pip-audit against the locked requirements.
2. `frontend/package.json`:
   - no version is `latest`, `*` or a range wider than the lockfile;
   - `svelte` is in `dependencies`;
   - `playwright` is in `devDependencies`, if the live harness imports it from `frontend`. Check `PLAYWRIGHT_MODULE` in `gate.sh` and `ci.yml` and say what you find.
3. `Dockerfile`: `FROM` lines are pinned by `@sha256:` digest, and `pip install uv` names a version.
4. `Cargo.toml` pins arrow at `=58.4.1`.

**Gate list:** the pytest commands.

**Report** `docs/loop/reports/spl23-b6a-tests.md`.
