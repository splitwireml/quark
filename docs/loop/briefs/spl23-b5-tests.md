# SPL-23 batch 5, logs and dev servers: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then SEC-7 and SEC-9 in `docs/security/threat-model.md`, including their **Patch** and **Test that fails today** notes.

**Task:** write failing tests; change no production logic.
1. **SEC-7.**
   - In `crates/quark-core/src/http/tests.rs`, capture tracing output and make a request that fails with a detail quoting a cell value and an absolute path. The log must contain neither, but must still hold the status, the route and an error class.
   - Guard test: the response body still carries the full detail.
2. **SEC-9.**
   - `quark-dev-server`: a request with `Host: evil.example:<port>` gets 403. `127.0.0.1:<port>` and `localhost:<port>` get 200.
   - Find the cheapest way to make the dev-server Host check testable, for example a router-builder function. Stub it.
   - Vite: a test, in Python like `tests/test_ci_supply_chain.py` or in a vitest, that `frontend/vite.config.ts` has no `0.0.0.0` host and no `trycloudflare` entry.
3. **Guard test:** the desktop app's existing token and Host checks are unchanged. Point to the existing tests that cover them, and don't duplicate them.

**Gate list:** the cargo, pytest and vitest filters.

**Report** `docs/loop/reports/spl23-b5-tests.md`.
