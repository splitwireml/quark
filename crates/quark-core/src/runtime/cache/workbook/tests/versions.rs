//! The check mirrors calamine's readers, so it must parse with the same quick-xml (ledger L42).

use super::super::check::check_workbook;
use super::super::fixtures::{ROWS, padded_workbook, workbook};
use super::budget::{MIB, SMALL, assert_too_large, saved};
use super::*;

/// Review P2-b (recheck 2): the check parses with the quick-xml calamine parses with, so a
/// calamine bump that moves it onto another quick-xml fails here.
#[test]
fn workbook_check_parses_with_the_quick_xml_calamine_uses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        manifest.contains("\ncalamine = \"=0.36.1\"\n"),
        "calamine is pinned exactly"
    );
    let pin = manifest
        .lines()
        .find_map(|line| line.strip_prefix("quick-xml = \"="))
        .and_then(|rest| rest.split('"').next())
        .expect("quick-xml is pinned exactly");
    let lock = std::fs::read_to_string(root.join("../../Cargo.lock")).unwrap();
    let packages: Vec<&str> = lock.split("[[package]]").collect();
    let versions: Vec<&str> = packages
        .iter()
        .filter(|package| package.contains("\nname = \"quick-xml\"\n"))
        .filter_map(|package| package.split("\nversion = \"").nth(1))
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let quick_xml_of = |name: &str| -> Vec<&str> {
        let package = packages
            .iter()
            .find(|package| package.contains(&format!("\nname = \"{name}\"\n")))
            .unwrap_or_else(|| panic!("{name} is in Cargo.lock"));
        package
            .lines()
            .filter_map(|line| line.trim().strip_prefix("\"quick-xml"))
            .map(|rest| match rest.trim_end_matches(['"', ',']).trim() {
                // Cargo leaves the version out while only one is locked.
                "" => versions[0],
                version => version,
            })
            .collect()
    };
    assert_eq!(quick_xml_of("calamine"), [pin]);
    assert_eq!(quick_xml_of("quark-core"), [pin]);
}

/// L43: `workbook.xml` has its own 16 MiB limit, well under the part budget.
#[test]
fn oversized_workbook_xml_is_rejected() {
    let (_dir, path) = saved(&padded_workbook(&[("xl/workbook.xml", MIB)]));
    check_workbook(&path, BUDGET).unwrap();

    let (_dir, path) = saved(&padded_workbook(&[("xl/workbook.xml", 17 * MIB)]));
    assert_too_large(check_workbook(&path, BUDGET));
    assert_too_large(sheet_names(&path).map(drop));
}

/// Review P1-d (recheck 3): calamine parses an OLE header before the zip and loops without bound
/// on an OLE/zip polyglot, so the check rejects the OLE signature first (ledger L44). The check
/// runs alone here; calamine is never called.
#[test]
fn workbook_check_rejects_an_ole_signature_before_any_zip_work() {
    let mut bytes = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    bytes.extend(workbook("xl/", ROWS, &[]));
    let (_dir, path) = saved(&bytes);

    let error = format!("{:#}", check_workbook(&path, SMALL).unwrap_err());
    assert!(
        error.contains("Password-protected or legacy (.xls)"),
        "unexpected error: {error}"
    );
}
