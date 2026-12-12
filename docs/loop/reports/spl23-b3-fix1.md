# SPL-23 b3 fix round 1 (spl23-b3-fix1)

- **P1-1:** self-test CSP step moved to a `CSP_STEP` const, spliced in only when `!tauri::is_dev()` (`src-tauri/src/self_test.rs`). Step body unchanged, so it stays non-vacuous in bundled builds.
- **P2-1:** Vite entries removed from `desktop_csp`. The `is_debug` parameter went with them, since debug and release now give the same policy (`csp.rs`, `lib.rs`). Tests: the debug-Vite test is gone; `policy_leaves_out_the_vite_dev_origin_in_debug_and_release` replaces the release-only one. Equality holds by construction (one code path). Deviation from the brief's wording: no `is_debug` argument left to compare.
- **SEC-8:** four one-line residuals (flood reconnect, 10 s keep-alive close, no drain on ctrl-c, hard-coded macOS cap) added to `docs/security/threat-model.md`.

Gate: `quick http::serve::tests csp::tests` PASSED; `cargo test -p quark --locked` 15 passed; `npm run dev` + `QUARK_SELF_TEST=1 cargo run -p quark` exit 0.
