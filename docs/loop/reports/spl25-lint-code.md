# SPL-25 #52: CI lint coverage

## Diff summary

- The `core` matrix installs the existing WebKitGTK packages on Linux, sets up Node 22, and builds the frontend before Rust checks.
- The matrix runs `cargo clippy --workspace --all-targets --locked -- -D warnings` on macOS, Windows, and Ubuntu. Its OS-specific Rust cache key is unchanged.
- Removed the redundant Clippy step and its build prerequisites from `lint`; retained its format check. Other jobs are unchanged.

## Checks

- `export PATH="$HOME/.cargo/bin:$PATH"; docs/loop/gate.sh quick`: exit 0.

```text
== fmt

== clippy
   Compiling quark v0.1.0 (/Users/mali/Development/quark-macos/src-tauri)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.37s

== GATE PASSED
```

- `ruby -ryaml -e 'YAML.load_file(".github/workflows/ci.yml"); puts "YAML parse: PASS"'`: `YAML parse: PASS`.
- `actionlint`: not installed; not run.
- `git diff --check -- .github/workflows/ci.yml`: exit 0, no output.

Windows and Ubuntu matrix execution remains unverified locally; CI will exercise those runners after push.
