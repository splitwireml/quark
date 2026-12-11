# SPL-23 batch 5, logs and dev servers: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: SEC-7 and SEC-9 in `docs/security/threat-model.md`, and the reports `docs/loop/reports/spl23-b5-tests.md` and `spl23-b5-code.md`.

Check:
1. **SEC-7.** Run failing requests against debug `quark-dev-server`: bad SQL with a literal value, a conversion error on a cell value, a missing file path, a formula error. Grep the logs for the value and the path. Also search the code for any other `tracing` or `eprintln` that logs details, SQL text or paths. Do errors are still diagnosable from the log, by class and route?
2. **SEC-9.**
   - Host spoofing: no Host header, `Host: 127.0.0.1:<port>.evil`, IPv6 `[::1]`, a case variant, a different port.
   - Vite with no host defaults to loopback, and the tunnel is opt-in.
   - Check the developer workflow still works: `npm run dev`, the live harness, pytest and `gate.sh`.
3. Look for anything else new in the diff.

**Gate:** run `docs/loop/gate.sh full`. It's the end of the plan, so this is the full suite plus the live job.

**Report** `docs/loop/reports/spl23-b5-review.md`: ranked findings, and a verdict: `ship` or `fix`.
