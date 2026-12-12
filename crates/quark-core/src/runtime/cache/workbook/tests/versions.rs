//! The check mirrors calamine's readers, so it must parse with the same quick-xml (ledger L42).

use super::super::check::{MAX_NAME, check_workbook};
use super::super::fixtures::{ROWS, SHEET, STYLES, padded_workbook, workbook};
use super::budget::{MIB, SMALL, assert_too_large, big_cell, edited, saved};
use super::*;

/// Review P2-b (recheck 2): the check parses with the quick-xml calamine parses with, so a
/// calamine bump that moves it onto another quick-xml fails here.
#[test]
fn workbook_check_parses_with_the_quick_xml_calamine_uses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    // Line-based, so a CRLF checkout (Windows) matches too (ledger L70).
    let has_line = |text: &str, wanted: &str| text.lines().any(|line| line.trim_end() == wanted);
    assert!(
        has_line(&manifest, "calamine = \"=0.39.0\""),
        "calamine is pinned exactly"
    );
    let pin = manifest
        .lines()
        .find_map(|line| line.trim_end().strip_prefix("quick-xml = \"="))
        .and_then(|rest| rest.split('"').next())
        .expect("quick-xml is pinned exactly");
    let lock = std::fs::read_to_string(root.join("../../Cargo.lock")).unwrap();
    let packages: Vec<&str> = lock.split("[[package]]").collect();
    let versions: Vec<&str> = packages
        .iter()
        .filter(|package| has_line(package, "name = \"quick-xml\""))
        .filter_map(|package| {
            package
                .lines()
                .find_map(|line| line.trim_end().strip_prefix("version = \""))
        })
        .filter_map(|rest| rest.split('"').next())
        .collect();
    let quick_xml_of = |name: &str| -> Vec<&str> {
        let package = packages
            .iter()
            .find(|package| has_line(package, &format!("name = \"{name}\"")))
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

/// `bytes` with its workbook part renamed `xl/book.xml`, as `_rels/.rels` may name it.
fn with_book_renamed(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Read, Write};
    let bytes = edited(bytes, "_rels/.rels", |rels| {
        rels.replace("xl/workbook.xml", "xl/book.xml")
    });
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut part = archive.by_index(index).unwrap();
        let mut content = Vec::new();
        part.read_to_end(&mut content).unwrap();
        let name = part.name().unwrap().replace("workbook.xml", "book.xml");
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&content).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// L68: since calamine 0.38, `_rels/.rels` names the workbook part. The check reads that name,
/// so the renamed part keeps its 16 MiB limit and its `.rels` still names the sheets to scan.
#[test]
fn workbook_check_follows_the_workbook_part_the_package_relationships_name() {
    let (_dir, path) = saved(&with_book_renamed(&workbook(
        "xl/",
        &big_cell(2 << 20),
        &[],
    )));
    assert_eq!(
        sheet_names(&path).unwrap(),
        ["Sheet1"],
        "calamine reads the renamed part"
    );
    let conn = Connection::open_in_memory().unwrap();
    assert_too_large(stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).map(drop));

    let padded = padded_workbook(&[("xl/workbook.xml", 17 * MIB)]);
    let (_dir, path) = saved(&with_book_renamed(&padded));
    assert_too_large(sheet_names(&path).map(drop));
}

/// L68: calamine 0.38 parses `theme/theme1.xml` for its colors when it opens a workbook, so the
/// check budgets it with the other whole parts, sheet names included.
#[test]
fn workbook_check_budgets_the_theme_part() {
    let (_dir, path) = saved(&padded_workbook(&[("xl/theme/theme1.xml", 2 * MIB)]));

    assert_too_large(check_workbook(&path, SMALL));
    assert_too_large(sheet_names(&path).map(drop));
}

/// L68: calamine 0.39 builds one `Style` per `<xf>`, each with a copy of its number format code.
/// A small `styles.xml` of many `<xf>` sharing one long code would take about 900 MB.
#[test]
fn workbook_check_bounds_the_styles_calamine_builds() {
    let styles = |xfs: usize| {
        let code = "0".repeat(900 << 10);
        let xf = "<xf numFmtId=\"164\"/>".repeat(xfs);
        let bytes = edited(&padded_workbook(&[]), STYLES, |sheet| {
            sheet.replace(
                "</styleSheet>",
                &format!(
                    "<numFmts count=\"1\"><numFmt numFmtId=\"164\" formatCode=\"{code}\"/></numFmts><cellXfs count=\"{xfs}\">{xf}</cellXfs></styleSheet>"
                ),
            )
        });
        saved(&bytes)
    };
    let (_dir, path) = styles(1_000);
    assert!(
        std::fs::metadata(&path).unwrap().len() < 64 << 10,
        "a small file"
    );
    assert_too_large(check_workbook(&path, BUDGET));
    assert_too_large(sheet_names(&path).map(drop));

    let (_dir, path) = styles(10);
    assert_eq!(sheet_names(&path).unwrap(), ["Sheet1"]);
}

/// Review N1 (b6b): quick-xml keeps the name of every open tag, even without end-name checks,
/// and a sheet has no size cap, so a small upload of deep nesting grew without bound. The check
/// fails once nesting passes a depth of 1,000, far above the 7 or so of a real worksheet.
#[test]
fn workbook_check_rejects_nesting_deeper_than_the_cap() {
    let nested = |extra: usize| {
        let rows = format!("{ROWS}{}{}", "<a>".repeat(extra), "</a>".repeat(extra));
        saved(&workbook("xl/", &rows, &[]))
    };
    // `<worksheet>` and `<sheetData>` hold the nesting, so 998 more is a depth of exactly 1,000.
    let (_dir, path) = nested(998);
    check_workbook(&path, BUDGET).unwrap();
    let (_dir, path) = nested(999);
    assert_too_large(check_workbook(&path, BUDGET));

    let (_dir, path) = saved(&padded_workbook(&[]));
    check_workbook(&path, BUDGET).unwrap();
}

/// `bytes` with the part `name` replaced, or added, by what `write` streams, so a test can hold a
/// part far larger than it could build as one string.
fn with_part(bytes: &[u8], name: &str, write: impl Fn(&mut dyn std::io::Write)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let part = archive.by_index_raw(index).unwrap();
        if part.name().unwrap() != name {
            out.raw_copy_file(part).unwrap();
        }
    }
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    out.start_file(name, options).unwrap();
    write(&mut out);
    out.finish().unwrap().into_inner()
}

/// Recheck N1b (b6b): the depth cap bounds how many names quick-xml keeps open, not their bytes.
/// A 2 MB upload of 990 nested tags, each named 1 MiB, held about 1 GiB of names; the check
/// refuses any element name past 1 KiB, so the first such tag fails.
#[test]
fn workbook_check_rejects_nested_tags_with_long_names() {
    let name = "a".repeat((MIB - 64) as usize);
    let bytes = with_part(&padded_workbook(&[]), SHEET, |out| {
        let head = format!("<worksheet><sheetData>{ROWS}");
        out.write_all(head.as_bytes()).unwrap();
        for _ in 0..990 {
            out.write_all(format!("<{name}>").as_bytes()).unwrap();
        }
    });
    assert!(bytes.len() < 8 << 20, "a small upload: {}", bytes.len());
    let (_dir, path) = saved(&bytes);
    assert_too_large(check_workbook(&path, BUDGET));
}

/// Recheck N1b (b6b): a name of exactly `MAX_NAME` bytes passes and one byte more is refused,
/// in a whole part and in a sheet; a long but legal name, 100 bytes, passes everywhere.
#[test]
fn workbook_check_caps_element_names_at_one_kib() {
    let nested = |part: &str, len: usize| {
        let name = "a".repeat(len);
        let element = format!("<{name}><b/></{name}>");
        let bytes = if part == SHEET {
            workbook("xl/", &format!("{ROWS}{element}"), &[])
        } else {
            with_part(&padded_workbook(&[]), part, |out| {
                out.write_all(format!("<theme>{element}</theme>").as_bytes())
                    .unwrap();
            })
        };
        saved(&bytes)
    };
    for part in [SHEET, "xl/theme/theme1.xml"] {
        for len in [100, MAX_NAME] {
            let (_dir, path) = nested(part, len);
            check_workbook(&path, BUDGET).unwrap();
        }
        let (_dir, path) = nested(part, MAX_NAME + 1);
        assert_too_large(check_workbook(&path, BUDGET));
    }
    let (_dir, path) = nested("xl/theme/theme1.xml", MAX_NAME + 1);
    assert_too_large(sheet_names(&path).map(drop));
}

/// Review P2-b (b6b): every `.rels` is read to find the workbook part before any whole part is
/// charged to the total, so together they get 4 MiB; a real package has a few KiB of them.
#[test]
fn workbook_check_caps_the_relationships_it_reads_first_at_four_mib() {
    let half = MIB / 2;
    let with = |count: usize| {
        let names: Vec<String> = (0..count).map(|i| format!("x{i}/_rels/.rels")).collect();
        let padding: Vec<(&str, u64)> = names.iter().map(|name| (name.as_str(), half)).collect();
        saved(&padded_workbook(&padding))
    };
    // Seven halves and the real `_rels/.rels` fit; eight halves alone fill the 4 MiB.
    let (_dir, path) = with(7);
    check_workbook(&path, BUDGET).unwrap();
    let (_dir, path) = with(8);
    assert_too_large(check_workbook(&path, BUDGET));
    assert_too_large(sheet_names(&path).map(drop));
}

/// Review P2-c (b6b): calamine also gives each `<xf>` with a built-in or unknown `numFmtId` its
/// own copy of the built-in code, up to 50 bytes (id 44), with no `<numFmt>` to count.
#[test]
fn styles_bound_counts_a_built_in_format_code_for_each_xf() {
    use super::super::styles::Styles;
    let mut styles = Styles::default();
    let xf = quick_xml::events::BytesStart::new("xf");
    styles.see(&quick_xml::events::Event::Start(xf), 20);
    assert!(styles.bytes() >= std::mem::size_of::<calamine::Style>() as u64 + 50);
}
