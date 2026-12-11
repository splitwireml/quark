# SPL-25 #45 visibility report

PASS: narrowed `http::deps`, `blocking`, `ApiJson` and its field, `Project` and its field, `EngineFor` and its field, `Reader`, and `Reader::new`, `run`, and `run_to_end` from `pub` to `pub(crate)`. No items in `http::deps` remain `pub`; searches of `src-tauri`, core binaries and integration tests found no external users. Public trait implementations retain their required associated items.

`Project` is constructed only in a unit test. Narrowing the module exposed a production dead-code warning; a non-test-only `expect(dead_code)` retains the existing extractor and its test without changing behavior. The first gate failed on that warning; a subsequent attempt exposed the expectation in test builds, and another caught formatting. These were corrected before the final gate.

Gate: `export PATH="$HOME/.cargo/bin:$PATH"; docs/loop/gate.sh quick architecture` — exit 0, formatting, workspace all-target clippy and filtered architecture tests passed.

Gate tail:

```text
     Running tests/time_zones.rs (target/debug/deps/time_zones-8362bf2c7cc844d7)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s

   Doc-tests quark

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests quark_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


== GATE PASSED
```
