# SPL-23 batch 4: fix round 1

Worker: spl23-b4-fix1. All three findings addressed (ledger L60).

- **P2-2.** `Engine.spill` is now `Option<Arc<EngineSpill>>`. `Engine::hold_spill` (used by the node, workspace, workbook and join openers) also gives a clone to `ResultCache`, which hands it to each result build thread; the thread drops its connection clone, then the guard. The folder goes with the last holder. Test: `spill_folder_outlives_its_engine_while_a_holder_remains`.
- **P2-3.** `import_connection` now also runs `SET max_temp_directory_size = '32GiB'`. Test: `the_import_connection_caps_spilling_at_32_gib` (reads `32.0 GiB`). The import connection is still never locked.
- **P2-1.** One "Residual" paragraph added to SEC-6 in `docs/security/threat-model.md`.

Gate: `docs/loop/gate.sh quick` (b4 filters plus the new tests): PASSED. `cargo test -p quark-core --locked`: all green (531 lib tests). The architecture 400-line test cap forced a compact import test.
