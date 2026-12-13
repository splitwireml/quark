# spl24-win-unlink report
- Commit eca000d: tests/test_backend.py adds `import stat` and `os.chmod(node['source'], stat.S_IWRITE)` before the unlink at the scroll_pages test, with a SEC-5 comment. No product code touched.
- Gate: `uv run pytest -q tests/test_backend.py -k scroll_pages` passed with default backend and with QUARK_TEST_BACKEND=rust (1 passed each, macOS). Windows itself not verified locally; CI will confirm.
- Not pushed.
