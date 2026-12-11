//! Tests for `~` expansion: which environment variable names the home folder and how a leading `~` resolves.

use super::{expand_path, expand_with_home, home_from};

#[test]
fn home_follows_python_expanduser_per_os() {
    let home = || Some("/home/me".into());
    let profile = || Some(r"C:\Users\me".into());
    assert_eq!(
        home_from(true, home(), profile()),
        Some(r"C:\Users\me".into())
    );
    assert_eq!(home_from(false, home(), profile()), Some("/home/me".into()));
    // Neither OS falls back to the other's variable, and an empty value is no home.
    assert_eq!(home_from(false, None, profile()), None);
    assert_eq!(home_from(true, home(), None), None);
    assert_eq!(home_from(false, Some("".into()), None), None);
}

#[test]
fn a_leading_tilde_expands_to_the_home_passed_in() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_path_buf();
    assert_eq!(
        expand_with_home("~/x", Some(home.clone())),
        expand_path(&home.join("x").to_string_lossy())
    );
    assert_eq!(
        expand_with_home("~", Some(home.clone())),
        expand_path(&home.to_string_lossy())
    );
}

/// #48: `source_path` resolves the path with `canonicalize`, which makes filesystem
/// syscalls; a slow disk must not hold the catalog lock.
#[test]
fn catalog_is_free_while_source_path_resolves_the_path() {
    use super::source_path;
    use crate::runtime::state::fixtures::{catalog_free_during, entry, project, started};

    let root = tempfile::tempdir().unwrap();
    let state = started(
        root.path(),
        &[entry(root.path(), "a", Some("p"))],
        &[project("p")],
    );

    let reader = state.clone();
    let (free, path) = catalog_free_during(&state, "canonicalize", move || {
        source_path(&reader, "p", "a")
    });

    assert_eq!(
        path.unwrap()["path"],
        expand_path(&root.path().join("a.csv").to_string_lossy())
            .to_string_lossy()
            .as_ref()
    );
    assert!(
        free,
        "the catalog stayed locked while source_path canonicalized the path"
    );
}
