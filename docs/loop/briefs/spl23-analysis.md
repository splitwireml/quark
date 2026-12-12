# SPL-23 security, step 0: analysis (no signing)

Read `docs/loop/briefs/_rules.md` first. You may write only two files:
- `docs/security/threat-model.md`;
- your report, `docs/loop/reports/spl23-analysis.md`.

Read ledger rows L19 and L32. Signing, notarization and Authenticode are **out of scope**: no credentials exist. SPL-19 (downloads) has just been fixed on this branch.

**The issue asks for** a threat model and ranked findings (P0, P1 or P2), each with a concrete failure scenario. Cover:
1. **Supply chain.**
   - Dependency audits:
     - Rust: `cargo audit` isn't installed. Use `cargo install --locked cargo-audit` into `~/.cargo/bin` if you need it; that's allowed.
     - npm: `cd frontend && npm audit --omit=dev`, then the full run.
     - Python: `uvx pip-audit` against the lockfile, if that's feasible.
   - Whether an SBOM is feasible.
   - CI pinning in `.github/workflows/*`:
     - actions pinned by tag, not by SHA;
     - the bundle job's `npx --yes @tauri-apps/cli@^2.12`;
     - the setup-* actions;
     - `permissions:` blocks.
2. **Runtime surface.**
   - The loopback API (`crates/quark-core/src/http/secure.rs`, `src-tauri/src/lib.rs`):
     - token lifetime and entropy;
     - reach from other local processes, and from web pages in a browser;
     - DNS rebinding, CORS and the Host check.
   - The SQL route against the DuckDB lockdown (`runtime/dirs.rs`): try reads outside the allowed folders, `ATTACH`, `INSTALL`/`LOAD` of extensions, `COPY TO`, `SET` to re-enable access, `read_text`/`glob`, and httpfs. **Prove or disprove each with a quick test you then delete**, or with a scratch binary.
   - The CSP (`connect-src http://127.0.0.1:*` allows any port).
   - The Tauri IPC surface: capabilities, plugins, `withGlobalTauri`.
   - Parsing untrusted CSV, XLSX and Parquet files: resource exhaustion, and path tricks in file names.
   - Any stored credentials.
   - Logs that leak the token or paths.
3. **The threat model.** Assets, actors (a malicious file, a malicious local web page, another local user or process, a compromised dependency) and trust boundaries.

**Output.**
- `docs/security/threat-model.md`: the threat model, with findings ranked P0, P1 or P2. Each finding gets an ID (SEC-n), file:line, a concrete failure scenario, evidence (what you ran), and a proposed patch with the test that would fail without it.
- Mark which findings need credentials (deferred) and which belong to SPL-27 (packaging).

**Report** `docs/loop/reports/spl23-analysis.md`: a short summary, the count by severity, and your suggested patch batches, grouped so each batch is one loop task.
