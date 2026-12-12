# SPL-23 batch 5, logs and dev servers: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then SEC-7 and SEC-9 in `docs/security/threat-model.md` (with their **Patch** notes) and `docs/loop/reports/spl23-b5-tests.md`.

**Task:** make the 4 red tests pass without weakening them.
- **SEC-7:** log the status, the route and the error class, never the `detail`. The response is unchanged. Check every other `tracing` call that might log cell values or paths: list them in your report and fix the obvious ones.
- **SEC-9:**
  - in `vite.config.ts`, use Vite's loopback default, and drop the tunnel entry;
  - add an opt-in `npm run dev:tunnel` script, or document `npm run dev -- --host` in the frontend README;
  - implement the dev-server Host check in `dev_app`.
  - Check that pytest, the live harness and `gate.sh` still work, since they use `127.0.0.1`.

**Gate:**
- the report's quick filters;
- `cargo test -p quark-core --locked`;
- the pytest file.

Before you finish, run `git status --short` and list every file changed.

**Report** `docs/loop/reports/spl23-b5-code.md`.
