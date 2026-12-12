# SPL-24 · Windows pytest fix: unlink a sealed upload (test-only)

## Failure (CI run 48993976360, core (windows-latest), step `uv run pytest -q`, QUARK_TEST_BACKEND=rust)
`tests/test_backend.py:578` `Path(node['source']).unlink()` → `PermissionError: [WinError 5] Access is denied`.

## Cause (orchestrator diagnosis)
T10b (50fef4f) seals uploads read-only (`runtime/files.rs::seal`). Python's `os.unlink` on Windows refuses
read-only files; Rust std ≥1.86 does not, so production delete (`remove_with_retry`) is fine.
Only site in tests/: line 578.

## Task
1. In that test, clear the read-only bit before unlinking (e.g. `os.chmod(path, stat.S_IWRITE)`), with a one-line
   comment naming the cause (uploads are sealed read-only, SEC-5). No product code changes.
2. Gate: `uv run pytest -q tests/test_backend.py -k scroll_pages` with default backend and with
   `QUARK_TEST_BACKEND=rust` (follow how CI builds/points at the Rust backend in .github/workflows/ci.yml).
3. Commit only `tests/test_backend.py` by named path (never `git add -A`). Message:
   `test(SPL-24): clear the read-only bit before unlinking a sealed upload` plus the attribution lines:
   Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
   Claude-Session: https://claude.ai/code/session_016JFCwLUT3GxKVNC4f9yc1m
4. Do not push. Write report to docs/loop/reports/spl24-win-unlink.md (do not commit it), then `hc send t1ct "spl24-win-unlink done: <sha>"`.
Never use rm -rf; no credentials.
