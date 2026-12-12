# SPL-23 batch 3, shell start-up: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then SEC-4 and SEC-8 in `docs/security/threat-model.md`, including each one's **Patch** and **Test that fails today**, then ledger row L33 (the 10 s header-read timeout).

**Task:** write failing tests and minimal stubs; change no production logic.
1. **SEC-4.**
   - A unit test on a pure policy builder, for example `fn desktop_csp(base: &str, port: u16, is_debug: bool) -> String` in `src-tauri`. Stub it.
     - The policy names the bound port and contains no `127.0.0.1:*`.
     - It keeps every other directive from `tauri.conf.json`.
     - In debug, it allows the Vite dev origin.
   - The self-test change (a fetch to another loopback port must raise `securitypolicyviolation`) runs only in a bundled app. Describe it for the code worker and say whether it can be checked locally on macOS (`QUARK_SELF_TEST=1`). Don't build it.
2. **SEC-8.** A test that serves the secured router through a new serve function with a short injected header-read timeout: connect, send nothing, and expect EOF within the timeout. Stub the function. Put it where both `src-tauri` and the dev server can share it, in `crates/quark-core/src/http`. Also a test that raising `RLIMIT_NOFILE` to the hard limit is attempted, if there's a cheap seam for it. If there isn't, say so.

**Gate list:** the cargo filters for `quark` and `quark-core`.

**Report** `docs/loop/reports/spl23-b3-tests.md`: the failure output, the stubs and the gate list.
