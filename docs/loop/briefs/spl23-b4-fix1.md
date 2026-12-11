# SPL-23 batch 4: fix round 1 (small)

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b4-review.md` and ledger row L60, which is binding.

- **P2-2:** make the spill guard shareable (for example `Arc<EngineSpill>`). The result build (`cache/result_build.rs`) holds a clone for as long as its cloned connection lives, so the folder is removed only after the last holder drops.
  - Test: start a build, or hold a clone, then drop the engine. The folder still exists while the clone lives and is gone afterwards.
- **P2-3:** give the import connection the 32 GiB `max_temp_directory_size`. Test it alongside the existing import-connection test.
- **P2-1:** add one line to SEC-6 in `docs/security/threat-model.md` saying which PRAGMAs and SETs still work after the lock (upstream), and that `check_select` guards them.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b4-tests.md`;
- `cargo test -p quark-core --locked` (full).

**Report** `docs/loop/reports/spl23-b4-fix1.md`.
