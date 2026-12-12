# SPL-23 batch 3: fix round 1 (small)

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `docs/loop/reports/spl23-b3-review.md` and ledger row L58, which is binding.

- **P1-1:** run the self-test's CSP step only when `!tauri::is_dev()`.
  - Verify locally that the debug self-test passes again: `cd frontend && npm run dev`, then `QUARK_SELF_TEST=1 cargo run -p quark`, which must exit 0.
  - Keep the step's non-vacuous assertion for bundled builds.
- **P2-1:** remove the Vite entries from `desktop_csp`. Change the debug test so it asserts the debug policy equals the release policy for the same port.
- **SEC-8:** add the accepted P2-2 to P2-5 residuals to its section in `docs/security/threat-model.md`, one line each.

**Gate:**
- `docs/loop/gate.sh quick http::serve::tests csp::tests`;
- `cargo test -p quark --locked`;
- the local self-test above.

**Report** `docs/loop/reports/spl23-b3-fix1.md`.
