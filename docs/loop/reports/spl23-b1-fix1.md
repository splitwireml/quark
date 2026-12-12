# SPL-23 batch 1 fix round 1

Worker: `spl23-b1-fix1`. Branch: `rust-desktop/macos-backlog`. Result: **PASS** for the scoped fix gates.

## Changes

- `.github/workflows/ci.yml`: bundle build invokes `node frontend/node_modules/@tauri-apps/cli/tauri.js build ${{ matrix.args }}` from the repository root, without a working-directory override. The CLI remains the installed, locked dependency.
- `tests/test_ci_supply_chain.py`: discovers both `.yml` and `.yaml`; recognizes action keys beyond the old anchored line pattern, but fails explicitly on unsupported forms, including flow mappings and local actions, per binding ledger L35. Accepted references must fully match `owner/repo[/path]@<40 hex>` or `docker://image@sha256:<64 hex>`.
- Added negative controls for mutable ordinary actions, flow mappings, local actions, `.yaml` workflows, mutable Docker tags, truncated Docker digests, malformed remote references, quoted keys and multiline values. Added positive controls for pinned remote actions, remote subpaths and Docker digests. Existing permission, npx, floating CLI and lockfile assertions remain in place.

## Verification

All commands prepend rustup's `$HOME/.cargo/bin` to PATH.

| Command | Result |
| --- | --- |
| `uv run pytest -q tests/test_ci_supply_chain.py` | PASS: 20 passed |
| `docs/loop/gate.sh quick` | PASS: formatting, workspace clippy, 11 architecture tests |
| `node frontend/node_modules/@tauri-apps/cli/tauri.js build --no-bundle --debug` from repo root | PASS: exit 0, built `target/debug/quark` |
| `git diff --check` | PASS |

Real build tail (full local output: `/tmp/spl23-b1-fix1-build.log`):

```text
   Compiling tao v0.37.1
   Compiling window-vibrancy v0.8.1
   Compiling muda v0.20.0
   Compiling tauri-runtime v2.12.1
   Compiling tauri-runtime-wry v2.12.1
   Compiling duckdb v1.10504.0 (https://github.com/duckdb/duckdb-rs?tag=v1.10504.0#452fc0b6)
   Compiling quark-core v0.1.0 (/Users/mali/Development/quark-macos/crates/quark-core)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3m 06s
       Built application at: /Users/mali/Development/quark-macos/target/debug/quark
```

The CLI discovered the sibling `src-tauri` app from the root and executed the frontend `beforeBuildCommand` before Rust compilation. Vite reported its existing default Svelte-config and large-chunk notices; neither blocked the build. Tauri automatically expanded the two shorthand dependencies in `src-tauri/Cargo.toml` to equivalent tables with empty feature lists. Those generated edits were restored after successful compilation; that file has no remaining diff. Pre-existing dirty files were preserved.

## Limits

No full suite, release bundle, cross-platform build or live GitHub runner execution. Digest controls check pin syntax, not image availability. This intentionally remains a conservative line-level workflow guard; unsupported recognized action-key forms fail explicitly instead of being recursively interpreted. No commits, remotes, Linear or credentials were touched.

Final scoped file SHA-256 values:

```text
15cf2abf17e9ddc314e5e5ea6600f2777dff737ea4e06c2f4bd7fd4d273647ea  .github/workflows/ci.yml
99f2859e3472fba86234d77fbf6c95342b293dffbdddf0b7e83e88aae0ad6811  tests/test_ci_supply_chain.py
```
