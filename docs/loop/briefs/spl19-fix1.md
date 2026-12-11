# SPL-19 desktop downloads, step 5: fix round 1

Read `docs/loop/briefs/_rules.md` first, then `CLAUDE.md`, and the review `docs/loop/reports/spl19-review.md`.

Fix all four findings, each the way the review's **Fix** line says:
- **R1 (P1), cleanup ownership:** give each self-test run an unguessable identifier. Bind its Requested URL and destination to it, consume that record once on Finished, and delete only that destination. Add the negative cleanup tests: another successful export, a similar prefix, and an unregistered Finished event.
- **R2 (P2), path disclosure:** the page gets the filename only, collision suffix included. The full `PathBuf` stays in Rust. Update the frontend contract and its tests, and assert that the payload has no parent directories.
- **R3 (P2), CI coverage:** run `cargo test -p quark --locked` in CI's `core` matrix job, which now builds the frontend and installs the Ubuntu packages. Show locally that a widened-policy mutation fails it, then revert the mutation.
- **R4 (P2), Escape:** Escape dismisses the saved-result state for every format, and focus returns to the trigger. Add interaction coverage in the style of the existing frontend tests.

**Gate:**
- `docs/loop/gate.sh quick download_`;
- `cargo test -p quark --locked`;
- `cd frontend && npm test && npm run check && npm run build`;
- the local self-test, if the code worker's method still works: `npm run dev`, then `QUARK_SELF_TEST=1 cargo run -p quark`.

**Report** `docs/loop/reports/spl19-fix1.md`: each finding marked fixed or open, the mutation evidence, and the gate tails.
