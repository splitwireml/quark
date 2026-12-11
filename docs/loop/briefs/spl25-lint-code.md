# SPL-25 #52: lint the Tauri crate on every OS

Read `docs/loop/briefs/_rules.md` first, and ledger rows L16 and L17 in `docs/loop/ledger.md`.

**Task:** edit `.github/workflows/ci.yml` so `src-tauri` is linted with `--all-targets` on macOS, Windows and Ubuntu. Today only the `lint` job (Ubuntu, no `--all-targets`) lints it.

Preferred approach: in the `core` matrix job, replace `cargo clippy -p quark-core --all-targets` with `cargo clippy --workspace --all-targets --locked -- -D warnings`. That job then needs:
- Node and `npm ci && npm run build` in `frontend` first, because the Tauri build needs `frontend/dist`;
- the WebKitGTK apt packages on Ubuntu, copied from the `lint` job.

Then drop the now-redundant clippy step from `lint` (keep its fmt step if nothing else covers fmt; `core` already runs fmt). Keep caching keys sensible. Don't change other jobs.

**Check:**
- `docs/loop/gate.sh quick` passes on this Mac;
- the YAML parses (`python3 -c 'import yaml,sys; yaml.safe_load(open(".github/workflows/ci.yml"))'`, or `ruby -ryaml`);
- if `actionlint` is installed, run it too.

**Report** `docs/loop/reports/spl25-lint-code.md`: the diff summary and the check output.
