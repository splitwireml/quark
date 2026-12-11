# SPL-23 batch 1, CI supply chain: code

Read `docs/loop/briefs/_rules.md` first, then SEC-1 and SEC-2 in `docs/security/threat-model.md`, then `docs/loop/reports/spl23-b1-tests.md`.

**Task:** make `tests/test_ci_supply_chain.py` pass without weakening it.
1. **Pin every `uses:`** to the commit SHA of the tag in use, with a `# vX.Y.Z` comment. Resolve each SHA with `gh api repos/<owner>/<repo>/git/ref/tags/<tag>`, dereferencing annotated tags to their commit. That's a read-only public API call, which is allowed.
2. **Add a top-level `permissions: contents: read`** to each workflow. Give a job more only if it truly needs it (artifact upload doesn't).
3. **Replace `npx --yes @tauri-apps/cli@^2.12`** with an exact `@tauri-apps/cli` devDependency in `frontend/package.json`. Install it with `npm install --save-dev --save-exact` at the version matching the `tauri` crate in `Cargo.lock`. The bundle job then runs it from the lockfile (`npm ci`, then `npx tauri build` or an npm script).
4. **Add `.github/dependabot.yml`** for github-actions, weekly, so the SHAs get updated.

**Gate:**
- `uv run pytest -q tests/test_ci_supply_chain.py`;
- `cd frontend && npm ci && npm test && npm run build`;
- `npx tauri --version` from `frontend`.

You can't run CI. The next push will prove the pins.

**Report** `docs/loop/reports/spl23-b1-code.md`: a table of action, tag and SHA, the CLI version, and the gate tails.
