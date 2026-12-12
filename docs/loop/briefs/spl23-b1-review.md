# SPL-23 batch 1, CI supply chain: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report.

**Scope:** the uncommitted diff:
- `.github/workflows/*`;
- `.github/dependabot.yml`;
- `frontend/package.json` and `package-lock.json`;
- `tests/test_ci_supply_chain.py`.

Context: SEC-1 and SEC-2 in `docs/security/threat-model.md`, and the reports `docs/loop/reports/spl23-b1-*.md`.

Check:
1. **The SHAs.** Each pinned SHA really is the commit of the tag named in its comment. Verify each with `gh api` (read-only), and dereference annotated tags.
2. **Permissions.** Does every job still work under `contents: read`? Look at artifact upload and download, caches, and anything that writes checks or comments.
3. **The bundle job.** It still builds with the locked CLI. The CLI version must match the `tauri` crate.
4. **The test.** It isn't trivially bypassable, for example by composite actions or `docker://`, and it has no remaining false positives.
5. **Dependabot.** The config is valid.

**Gate:**
- `uv run pytest -q tests/test_ci_supply_chain.py`;
- `cd frontend && npm ci && npx tauri --version`.

**Report** `docs/loop/reports/spl23-b1-review.md`: ranked findings, and a verdict: `ship` or `fix`.
