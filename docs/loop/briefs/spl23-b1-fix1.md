# SPL-23 batch 1: fix round 1

Read `docs/loop/briefs/_rules.md` first, then the review `docs/loop/reports/spl23-b1-review.md` and ledger row L35, which is binding and narrows finding 2.

1. **P1, the bundle working directory.** Run the locked CLI from the repo root, for example `node frontend/node_modules/@tauri-apps/cli/tauri.js build ${{ matrix.args }}`, with no `working-directory`. Verify it with a **real** local run from the repo root:
   `node frontend/node_modules/@tauri-apps/cli/tauri.js build --no-bundle --debug`
   It must find the app and finish building. Put the tail in your report.
2. **P2, action-check bypasses**, per L35:
   - glob both `.yml` and `.yaml`;
   - any `uses:` that is neither `owner/repo[/path]@<40-hex>` nor a digest-pinned `docker://` fails with a clear message, and that covers local `./` actions too;
   - add a negative control for each bypass route the review reproduced.
3. **P2, Docker false positive:** `docker://image@sha256:<64 hex>` passes; a mutable tag fails. Add a positive and a negative control.

You may strengthen `tests/test_ci_supply_chain.py`, but never weaken an existing assertion.

**Gate:**
- `uv run pytest -q tests/test_ci_supply_chain.py`;
- the real build above.

**Report** `docs/loop/reports/spl23-b1-fix1.md`.
