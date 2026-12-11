//! The webview's Content Security Policy, pinned to the API's bound port at start-up (SEC-4).

/// `base` is the policy from `tauri.conf.json`. Returns it with `connect-src` narrowed to
/// `'self' http://127.0.0.1:<port>`. Debug and release get the same policy: `tauri dev` loads
/// `devUrl`, which never gets the runtime CSP.
pub(crate) fn desktop_csp(base: &str, port: u16) -> String {
    let connect = format!("connect-src 'self' http://127.0.0.1:{port}");
    base.split(';')
        .map(str::trim)
        .filter(|directive| {
            !directive.is_empty() && directive.split_whitespace().next() != Some("connect-src")
        })
        .chain([connect.as_str()])
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests;
