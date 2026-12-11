# SPL-23 batch 6a, dependencies and audit: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- SEC-10, SEC-11 and SEC-12 in `docs/security/threat-model.md`, including their **Evidence** and **Patch** notes (the `cargo update` set is listed there);
- ledger rows L64 and L65, which are binding;
- `docs/loop/reports/spl23-b6a-tests.md`.

**Task:** make the 11 red tests pass, and clear the advisories that are in scope.
1. **Rust:**
   - run the `cargo update -p ...` set from SEC-10, and set arrow to `=58.4.1`. Do **not** touch calamine, rust_xlsxwriter or quick-xml: those are 6b.
   - Install cargo-audit at the version you pin in CI (`cargo install cargo-audit --version X --locked`). Run it, and write `.cargo/audit.toml` with a reason for each ignored ID. The calamine and rust_xlsxwriter advisories are ignored there, with the reason "6b, L64".
2. **npm:**
   - run `npm audit fix` and move vite to 8.1.6 or later;
   - replace every `latest` with the exact version now in the lockfile;
   - move svelte to dependencies;
   - add playwright per L65, and update `ci.yml` and `docs/loop/gate.sh`;
   - `npm audit --audit-level=high` must pass.
3. **Python:** run `uv lock --upgrade-package certifi`, and get pip-audit to pass on the exported requirements.
4. **Docker:** pin `FROM` by digest, using `docker buildx imagetools inspect` or `crane digest` if either is available. If you can't get a digest without credentials, report it and leave it red. Pin `uv` by version.
5. **CI:** add the `audit` job, with actions pinned by SHA like the rest of the file. Add the SBOM step only if it's a few lines (L64); otherwise say so.

**Gate:** run `docs/loop/gate.sh full` (the full suite plus the live job), plus the pytest guard and `cargo audit`. Run `cargo build` on all workspace members, because dependency bumps can break the shell.

Before you finish, list every changed file from `git status --short`.

**Report** `docs/loop/reports/spl23-b6a-code.md`. It must include the advisories cleared, the advisories ignored with their reasons, and the version changes.
