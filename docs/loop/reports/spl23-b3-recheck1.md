# SPL-23 batch 3: recheck round 1

Worker: spl23-b3-recheck1. Read-only, nothing committed. Checked against `spl23-b3-review.md`, ledger L58 and `spl23-b3-fix1.md`.

**Verdict: `ship`.** P1-1 and P2-1 are fixed, the SEC-8 notes are accurate, and there are no new P0 or P1 findings.

## Gate

- `docs/loop/gate.sh quick http::serve::tests csp::tests`: **GATE PASSED**. Results: 5 serve tests and 3 csp tests pass, and the 11 architecture tests pass.
- `cargo test -p quark --locked`: 15 passed, 0 failed. The count was 16 before; one test was replaced and one removed, as fix1 reports.
- Local debug self-test (`npm run dev`, then `QUARK_SELF_TEST=1 cargo run -p quark`): **exit 0**. The log shows `transport self-test finished is_passed=true`.
- Bundled-mode self-test: **exit 0**, `is_passed=true`. I ran `cargo build -p quark --features tauri/custom-protocol` (a debug build, which is what `tauri build --debug` compiles), stopped Vite, then ran `QUARK_SELF_TEST=1 target/debug/quark`.

## Findings from the review

| ID | Status | Evidence |
|---|---|---|
| P1-1 | **fixed** | `self_test.rs:111`: `CSP_STEP` is spliced in only when `!tauri::is_dev()`. The dev self-test now exits 0. |
| P2-1 | **fixed** | The Vite entries are gone from `desktop_csp`, and so is `is_debug`. `policy_leaves_out_the_vite_dev_origin_in_debug_and_release` checks that `5173` is absent. |
| P2-2 to P2-5 | **fixed** (noted) | `threat-model.md` SEC-8, "Accepted residuals (L58)". All four bullets match the review's measurements and mechanisms: the reconnecting flood with the 10 240 and 256 thresholds and no connection cap (SPL-24), the 10 s keep-alive close, no drain on ctrl-c, and the hard-coded 10 240 macOS cap that fails with only a warning. |

## Brief item 3: the CSP step in a bundled build

**`tauri::is_dev()` is `false` in a bundle.**
- The function is `!cfg!(feature = "custom-protocol")` (`tauri-2.12.1/src/lib.rs:317`).
- `src-tauri/Cargo.toml` declares no such feature of its own. The Tauri CLI adds the feature itself: the CLI 2.12.1 native binary (`@tauri-apps/cli-darwin-arm64`) contains the literal `tauri/custom-protocol` that it passes to cargo.
- CI's bundle job runs `tauri.js build`, then the bundled binary with `QUARK_SELF_TEST=1` (`ci.yml:107-113`). So the step runs in CI's bundle job.

**The bundled step ran and passed, and that run cannot have been vacuous.**
- In the custom-protocol run, Vite was stopped (`curl :5173` returned `000`), so the page had to come from embedded assets. That means `is_dev()` was false and `CSP_STEP` was included.
- The step resolves only on a `securitypolicyviolation` whose `effectiveDirective` is `connect-src` and whose `blockedURI` is on the other port. It got one, so the runtime CSP was enforced.

**Nothing in the step lets it pass when it should fail.**
- If no matching violation fires, the 3 s timer rejects. The page script then throws before the final `POST /api/self-test`, and the process exits 1 after 30 s.
- The listener is registered before the fetch.
- If the `__CSP_STEP__` placeholder ever stopped matching, the literal `__CSP_STEP__` would remain in the script as a bare identifier. That throws a `ReferenceError`, so a drifted placeholder fails loudly too.
- The `startsWith` prefix nit from the review can't cause a false pass. `other` is `port - 1`, which is never a string prefix of the allowed `port`.
- I did not run a mutation that widens the CSP, because this round is read-only. The argument above and the review's vacuity check cover it.

**Side effect of my run.** `target/debug/quark` is now the custom-protocol build. The next plain `cargo run -p quark` relinks it without the feature, so nothing in the repo changed.

## Brief item 4: the diff since the review

- **`desktop_csp(base, port)`** has one caller, `lib.rs:45`, and it passes the new two arguments. The build and clippy pass. Nothing else referenced `is_debug` for the CSP. `downloads.rs` and `lib.rs:86,147` still use `cfg!(debug_assertions)` for origins and navigation, but that code predates this batch and is outside it.
- **New code:** only `CSP_STEP`, the splice, the `csp.rs` simplification, the test change and the threat-model bullets. None of them introduce a new issue.

## New findings

- **P2-6 (nit).** `csp::tests::release_policy_names_only_the_bound_port` still says "release", but there is now a single policy for every build. Renaming it is optional; it doesn't block anything.

No P0 or P1.
