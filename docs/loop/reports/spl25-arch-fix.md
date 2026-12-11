# SPL-25 architecture fix

**PASS** — Runtime source lock tests now construct a CSV SourceRecord with the existing runtime fixtures, open its engine, and call register_source directly. The two lock probes and their postconditions remain intact. No architecture rule or existing test was weakened. The production source was restored after the negative control.

## Negative control

Temporarily held the catalog guard across both dropping the old workspace and queue_import, replacing the current post-drop check only for this probe. `cargo test -p quark-core --locked catalog_is_free_while_register_source -- --test-threads=1` exited 101. Both tests failed independently with their intended assertions:

```text
running 2 tests
test runtime::sources::tests::catalog_is_free_while_register_source_drops_the_workspace_engine ... FAILED
test runtime::sources::tests::catalog_is_free_while_register_source_queues_the_import ... FAILED

failures:

---- runtime::sources::tests::catalog_is_free_while_register_source_drops_the_workspace_engine stdout ----

thread 'runtime::sources::tests::catalog_is_free_while_register_source_drops_the_workspace_engine' (41681610) panicked at crates/quark-core/src/runtime/sources/tests.rs:128:5:
the catalog stayed locked while register_source dropped the old workspace engine
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- runtime::sources::tests::catalog_is_free_while_register_source_queues_the_import stdout ----

thread 'runtime::sources::tests::catalog_is_free_while_register_source_queues_the_import' (41681676) panicked at crates/quark-core/src/runtime/sources/tests.rs:147:5:
the catalog stayed locked while register_source queued the import


failures:
    runtime::sources::tests::catalog_is_free_while_register_source_drops_the_workspace_engine
    runtime::sources::tests::catalog_is_free_while_register_source_queues_the_import

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 459 filtered out; finished in 4.10s
```

## Gate

`docs/loop/gate.sh quick catalog_is_free_while register_source` — exit 0; fmt and workspace all-target clippy passed; architecture: 11 passed, 0 filtered; requested filters: 4 and 6 passed respectively. Tail:

```text
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

== test register_source
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test runtime::sources::tests::catalog_is_free_while_register_source_queues_the_import ... ok
test runtime::sources::tests::register_source_skips_import_if_deleted_while_workspace_drops ... ok
test runtime::sources::tests::catalog_is_free_while_register_source_drops_the_workspace_engine ... ok
test runtime::state::tests::register_source_replacement_ignores_the_old_import_completion ... ok
test runtime::sources::tests::register_source_with_same_id_keeps_the_first_publication ... ok
test runtime::sources::tests::register_source_skips_import_if_replaced_while_workspace_drops ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 455 filtered out; finished in 0.14s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

== GATE PASSED
```
