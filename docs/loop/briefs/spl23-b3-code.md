# SPL-23 batch 3, shell start-up: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- SEC-4 and SEC-8 in `docs/security/threat-model.md`, including their **Patch** notes;
- ledger row L33 (the 10 s header-read timeout);
- `docs/loop/reports/spl23-b3-tests.md`: the stubs, the tests, the self-test plan and the gate list.

**Task:** make the red tests pass without weakening them.
- **SEC-4.** Bind the listener before building the app. Set the runtime CSP from `desktop_csp`, naming only the bound port. Debug keeps the Vite origin.
  - Implement the self-test check from the tests report: a fetch to another loopback port must raise `securitypolicyviolation`.
  - Verify it locally if you can: `cd frontend && npm run dev`, then `QUARK_SELF_TEST=1 cargo run -p quark`. If debug can't exercise it, say why.
- **SEC-8.** Implement the shared `serve` with hyper-util's http1 `header_read_timeout` (10 s in production, injectable for tests). Use it from `src-tauri` and from the dev server. Raise the soft `RLIMIT_NOFILE` to the hard limit at start-up, where the tests report says.

**Gate:**
- `docs/loop/gate.sh quick http::serve::tests csp::tests`;
- `cargo test -p quark --locked`;
- `cargo test -p quark-core --locked` (full).

**Report** `docs/loop/reports/spl23-b3-code.md`.
