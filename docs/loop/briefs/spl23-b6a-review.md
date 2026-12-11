# SPL-23 batch 6a, dependencies and audit: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: SEC-10, SEC-11 and SEC-12, ledger rows L64 and L65, and the reports `docs/loop/reports/spl23-b6a-tests.md` and `spl23-b6a-code.md`.

Check:
1. **Version changes.**
   - Read the `Cargo.lock`, `package-lock.json` and `uv.lock` diffs. Is anything unexpected bumped, a major version for example, or a new transitive crate from an unknown publisher?
   - Are calamine, quick-xml and zip still at their pinned versions (L64)?
   - Read the changelogs of the bumped crates that matter: arrow, duckdb if touched, tokio, hyper, tauri if touched. Do they have behavior changes that affect us?
2. **Ignore list.** Each ignored advisory has a true reason, and nothing reachable is ignored without a plan.
3. **The audit job in CI.** It's pinned, it fails on a new advisory, and it won't flake on the network.
   - Check `PLAYWRIGHT_MODULE` points at `frontend/node_modules/playwright` in both `ci.yml` and `gate.sh`.
   - Check the webkit install still happens.
4. **Docker digests** match the tags they claim, and uv is pinned.
5. **Svelte in dependencies:** did the build output change? Compare the `dist` bundle size before and after.

**Gate:**
- the supply-chain pytest;
- `cargo build` for all workspace members;
- `docs/loop/gate.sh quick`.

The code worker already passed the full gate, so don't rerun it.

**Report** `docs/loop/reports/spl23-b6a-review.md`: ranked findings, and a verdict: `ship` or `fix`.
