# SPL-23 batch 5 tests (SEC-7, SEC-9)

Tests written; no production logic changed. Nothing committed.

## Failing tests (red today, for the right reason)
- `http::tests::failure_logs_leave_out_cell_values_and_paths` (`crates/quark-core/src/http/tests.rs`): a handler fails 422 with a detail quoting `'123-45-6789'` and `/Users/alice/secret/people.csv`. Asserts the response body keeps the full detail (guard), and the log holds `request failed`, the route, `422` and the class `Conversion Error` but none of the value, the path, `people.csv` or `INT32`. Fails today: the log line carries the whole detail.
- `tests::dev_app_answers_only_loopback_hosts` (`crates/quark-core/src/bin/quark-dev-server/tests.rs`): `Host: evil.example:4242` and bare `evil.example` get 403; `127.0.0.1:4242` and `localhost:4242` get 200. Fails today: evil gets 200.
- `tests/test_dev_servers.py::test_vite_config_binds_no_lan_host` and `::test_vite_config_allows_no_tunnel_host`: `frontend/vite.config.ts` has no `0.0.0.0` and no `trycloudflare`. Both fail today.

## Stub
`dev_app(state, port) -> Router` in `quark-dev-server.rs`, currently `router(state)`; `main` calls it with the bound port. Code worker adds the Host layer there (reject unless Host is `127.0.0.1:<port>` or `localhost:<port>`). The `_port` parameter and the `ponytail:` comment are to be dropped then.

## Guards (existing, not duplicated)
Desktop token and Host checks live in `crates/quark-core/src/http/secure/tests.rs`: `wrong_host_is_403`, `wrong_host_without_token_is_forbidden`, plus the token and CORS tests beside them. `secure.rs` is untouched.

## Gate list
- cargo: `failure_logs_leave_out_cell_values_and_paths`, `dev_app_answers_only_loopback_hosts`, and guards `requests_are_logged_without_secrets`, `wrong_host_is_403`, `wrong_host_without_token_is_forbidden`
- pytest: `tests/test_dev_servers.py` (run with `uv run pytest`; bare python3 has no pytest)
- vitest: none (the Vite check is pytest)

`cargo fmt --check` clean; `cargo test --no-run` builds.
