# SPL-23 batch 3, shell start-up: review

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This review is **read-only** except your report and scratch files outside the repo.

**Scope:** the uncommitted diff. Context: SEC-4 and SEC-8 in `docs/security/threat-model.md`, ledger rows L33 and L57, and the reports `docs/loop/reports/spl23-b3-tests.md` and `spl23-b3-code.md`.

Check:
1. **The CSP.**
   - Is the runtime policy really what the webview enforces in a bundled build? Tauri injects the CSP into assets served through its custom protocol. Check that `config_mut` happens early enough.
   - Debug's allowance for the Vite origin.
   - Does any directive get lost compared with `tauri.conf.json`?
   - IPv6 (`[::1]`) or `localhost`, as against `127.0.0.1`.
2. **The self-test.**
   - The debug self-test now fails at the CSP step, because the Vite page has no CSP. Should that step run only when a CSP is present (a bundled or custom-protocol build), so the local self-test SPL-19 relies on still works? Recommend one way.
   - Check that the violation check can't pass vacuously.
3. **Serve.**
   - The header-read timeout really closes idle sockets: rerun the idle-socket flood from SEC-8 against the dev server under `ulimit -n 256`.
   - Keep-alive, and long-running requests (large exports and imports) aren't cut off by the timeout.
   - Graceful shutdown still works.
   - The dev server uses the same function.
4. **The rlimit raise:** errors handled, and no panic on platforms without a hard limit.

**Gate:**
- `docs/loop/gate.sh quick http::serve::tests csp::tests`;
- `cargo test -p quark --locked`.

**Report** `docs/loop/reports/spl23-b3-review.md`: ranked findings, and a verdict: `ship` or `fix`.
