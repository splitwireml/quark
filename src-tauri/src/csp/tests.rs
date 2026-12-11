//! Tests for the port-pinned CSP.

use super::desktop_csp;

const PORT: u16 = 54_321;

/// The policy `tauri.conf.json` ships, so these tests follow any change to it.
fn configured() -> String {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    config["app"]["security"]["csp"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// `(name, sources)` for each directive, in order.
fn directives(policy: &str) -> Vec<(String, Vec<String>)> {
    policy
        .split(';')
        .filter_map(|directive| {
            let mut words = directive.split_whitespace().map(str::to_owned);
            Some((words.next()?, words.collect()))
        })
        .collect()
}

fn connect_src(policy: &str) -> Vec<String> {
    let found = directives(policy)
        .into_iter()
        .filter(|(name, _)| name == "connect-src")
        .map(|(_, sources)| sources)
        .collect::<Vec<_>>();
    assert_eq!(found.len(), 1, "one connect-src in {policy}");
    found.into_iter().next().unwrap_or_default()
}

#[test]
fn release_policy_names_only_the_bound_port() {
    let policy = desktop_csp(&configured(), PORT);
    assert!(!policy.contains("127.0.0.1:*"), "{policy}");
    assert!(!policy.contains(":*"), "{policy}");
    assert_eq!(
        connect_src(&policy),
        ["'self'", "http://127.0.0.1:54321"],
        "{policy}"
    );
}

#[test]
fn policy_keeps_every_other_configured_directive() {
    let base = configured();
    let others = |policy: &str| {
        directives(policy)
            .into_iter()
            .filter(|(name, _)| name != "connect-src")
            .collect::<Vec<_>>()
    };
    let policy = desktop_csp(&base, PORT);
    assert_eq!(others(&policy), others(&base), "{policy}");
}

#[test]
fn policy_leaves_out_the_vite_dev_origin_in_debug_and_release() {
    let policy = desktop_csp(&configured(), PORT);
    assert!(!policy.contains("5173"), "{policy}");
}
