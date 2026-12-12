//! SEC-3: the parts calamine loads whole are checked against an inflation budget, and every part
//! it parses against an event cap, first.

use super::super::check::{add_targets, check_workbook, is_whole_part};
use super::super::fixtures::{
    ROWS, SHARED_STRINGS, SHEET, STYLES, padded_workbook, understate_size, workbook,
};
use super::*;

pub(super) const MIB: u64 = 1 << 20;
pub(super) const SMALL: Budget = Budget {
    part: MIB,
    total: MIB + MIB / 2,
    run: 64 << 10,
};

pub(super) fn saved(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.xlsx");
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
}

pub(super) fn assert_too_large(result: Result<()>) {
    let error = format!("{:#}", result.expect_err("the workbook is over budget"));
    assert!(
        error.contains("Workbook is too large to open"),
        "unexpected error: {error}"
    );
}

#[test]
fn workbook_check_budget_matches_the_ledger() {
    assert_eq!(
        BUDGET,
        Budget {
            part: 256 * MIB,
            total: 1024 * MIB,
            run: MIB,
        }
    );
}

#[test]
fn workbook_check_rejects_shared_strings_over_the_part_budget() {
    let (_dir, path) = saved(&padded_workbook(&[(SHARED_STRINGS, 2 * MIB)]));
    assert_eq!(sheet_names(&path).unwrap(), ["Sheet1"], "a valid workbook");

    assert_too_large(check_workbook(&path, SMALL));
}

#[test]
fn workbook_check_rejects_parts_over_the_total_budget() {
    let each = MIB * 9 / 10;
    let (_dir, path) = saved(&padded_workbook(&[(SHARED_STRINGS, each), (STYLES, each)]));

    assert_too_large(check_workbook(&path, SMALL));
}

#[test]
fn workbook_check_counts_inflated_bytes_not_declared_sizes() {
    let mut bytes = padded_workbook(&[(SHARED_STRINGS, 2 * MIB)]);
    understate_size(&mut bytes, SHARED_STRINGS, 16);
    let (_dir, path) = saved(&bytes);

    assert!(check_workbook(&path, SMALL).is_err());
}

#[test]
fn workbook_check_passes_a_normal_workbook() {
    let (_dir, path) = saved(&padded_workbook(&[]));

    check_workbook(&path, SMALL).unwrap();
    check_workbook(&path, BUDGET).unwrap();
    assert_eq!(sheet_names(&path).unwrap(), ["Sheet1"]);
}

#[test]
fn workbook_check_accepts_exact_budgets_and_rejects_one_byte_less() {
    let bytes = padded_workbook(&[]);
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut exact = Budget {
        part: 0,
        total: 0,
        run: MIB,
    };
    let whole = [
        "_rels/.rels",
        "xl/workbook.xml",
        "xl/_rels/workbook.xml.rels",
        SHARED_STRINGS,
        STYLES,
    ];
    for index in 0..archive.len() {
        let part = archive.by_index(index).unwrap();
        if whole.contains(&part.name().unwrap().as_ref()) {
            exact.part = exact.part.max(part.size());
            exact.total += part.size();
        }
    }
    let (_dir, path) = saved(&bytes);

    check_workbook(&path, exact).unwrap();
    assert_too_large(check_workbook(
        &path,
        Budget {
            part: exact.part - 1,
            ..exact
        },
    ));
    assert_too_large(check_workbook(
        &path,
        Budget {
            total: exact.total - 1,
            ..exact
        },
    ));
    check_workbook(
        &path,
        Budget {
            part: u64::MAX,
            total: u64::MAX,
            run: u64::MAX,
        },
    )
    .unwrap();
}

#[test]
fn workbook_check_ignores_worksheets_because_they_stream() {
    let (_dir, path) = saved(&padded_workbook(&[(SHEET, 4 * MIB)]));

    check_workbook(&path, SMALL).unwrap();
    let conn = Connection::open_in_memory().unwrap();
    let columns = stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).unwrap();
    assert_eq!(names(&columns), ["name"]);
}

/// Review P0: `_rels/.rels` decides the folder calamine reads its whole parts from, so moving
/// them under `xl/worksheets/` must not move them out of the budget.
#[test]
fn workbook_check_budgets_parts_relocated_by_the_package_relationships() {
    let dir = "xl/worksheets/";
    let shared = "xl/worksheets/sharedStrings.xml";
    let (_dir, path) = saved(&workbook(dir, ROWS, &[(shared, 2 * MIB)]));
    assert_eq!(
        sheet_names(&path).unwrap(),
        ["Sheet1"],
        "calamine reads this layout"
    );

    assert_too_large(check_workbook(&path, SMALL));
}

#[test]
fn workbook_check_names_whole_parts_by_basename_as_calamine_looks_them_up() {
    for name in [
        "_rels/.rels",
        "XL/_RELS/.RELS",
        "xl/worksheets/workbook.xml",
        "a/b/Workbook.XML.rels",
        "xl/worksheets/sub\\SharedStrings.xml",
        "styles.xml",
    ] {
        assert!(is_whole_part(name), "{name}");
    }
    for name in [
        "xl/worksheets/sheet1.xml",
        "xl/media/image1.png",
        "xl/embeddings/oleObject1.bin",
        "[Content_Types].xml",
        "xl/sharedStrings.xml.bak",
    ] {
        assert!(!is_whole_part(name), "{name}");
    }
}

/// Review P2-a: calamine never reads media or embedded objects, so they are neither inflated
/// nor counted, however large.
#[test]
fn workbook_check_ignores_media_and_embeddings() {
    let (_dir, path) = saved(&padded_workbook(&[
        ("xl/media/image1.png", 2 * MIB),
        ("xl/embeddings/oleObject1.bin", 2 * MIB),
    ]));

    check_workbook(&path, SMALL).unwrap();
    assert_eq!(sheet_names(&path).unwrap(), ["Sheet1"]);
}

/// Sheet data with a header row and one data cell of `bytes` inline text.
pub(super) fn big_cell(bytes: usize) -> String {
    let text = "A".repeat(bytes);
    format!("{ROWS}<row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>{text}</t></is></c></row>")
}

/// Review P1: calamine buffers each XML event of a sheet whole, so one 2 MiB cell is rejected
/// wherever `workbook.xml.rels` puts the sheet.
#[test]
fn workbook_check_rejects_a_two_mib_data_cell() {
    for dir in ["xl/", "xl/media/"] {
        let (_dir, path) = saved(&workbook(dir, &big_cell(2 << 20), &[]));

        assert_too_large(check_workbook(&path, BUDGET));
        let conn = Connection::open_in_memory().unwrap();
        assert_too_large(
            stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).map(drop),
        );
    }
}

#[test]
fn workbook_check_passes_a_cell_under_the_run_cap() {
    let (_dir, path) = saved(&padded_workbook(&[]));
    check_workbook(&path, BUDGET).unwrap();

    let (_dir, path) = saved(&workbook("xl/", &big_cell(60 << 10), &[]));
    check_workbook(&path, SMALL).unwrap();
    let conn = Connection::open_in_memory().unwrap();
    assert_eq!(
        names(&stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).unwrap()),
        ["name"]
    );
}

/// Every kind of markup ends where quick-xml ends it, not at the first `>`: a run with a `>`
/// every KiB is still one event.
#[test]
fn workbook_check_bounds_markup_as_quick_xml_reads_it() {
    let filler = format!("{}>", "A".repeat(1023)).repeat(128);
    let cases = [
        format!("<!--{filler}-->"),
        format!("<![CDATA[{filler}]]>"),
        format!("<?pi {filler}?>"),
        format!("<row r=\"2\" x=\"{filler}\"></row>"),
        format!("<row r=\"2\" x='{filler}'></row>"),
        "<!DOCTYPE x>".to_owned(),
    ];
    for markup in cases {
        let (_dir, path) = saved(&workbook("xl/", &format!("{ROWS}{markup}"), &[]));

        assert_too_large(check_workbook(&path, SMALL));
    }
    let short = [
        "<!---->A".repeat(1 << 14),
        "<![CDATA[]]>A".repeat(1 << 14),
        "<?pi?>A".repeat(1 << 14),
        "<row r=\"9\" x='\"'/>".repeat(1 << 14),
    ];
    for markup in short {
        let (_dir, path) = saved(&workbook("xl/", &format!("{ROWS}{markup}"), &[]));

        check_workbook(&path, SMALL).unwrap();
    }
}

#[test]
fn workbook_check_runs_count_across_whole_parts_too() {
    let text = "A".repeat(128 << 10);
    let mut bytes = padded_workbook(&[]);
    let (_dir, path) = saved(&bytes);
    check_workbook(&path, SMALL).unwrap();

    bytes = workbook("xl/", &format!("{ROWS}<!--{text}-->"), &[]);
    let (_dir, path) = saved(&bytes);
    assert_too_large(check_workbook(&path, SMALL));
}

#[test]
fn workbook_check_reads_sheet_targets_only_from_plain_relationships() {
    let wanted: HashSet<String> = ["sheet1.xml", "b.xml", "other.xml"]
        .map(String::from)
        .into();
    let mut named = HashSet::new();
    assert!(add_targets(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><R Target=\"worksheets/Sheet1.xml\" T='/a\\B.XML'/>",
        &wanted,
        &mut named
    ));
    assert_eq!(
        named,
        HashSet::from(["sheet1.xml".to_owned(), "b.xml".to_owned()])
    );

    for rels in [
        b"<R Target=\"a&#x2F;b\"/>".as_slice(),
        b"<?xml version=\"1.0\" encoding=\"iso-2022-kr\"?><R/>",
        b"<?xml encoding = \"UTF-8\"?><R/>",
        b"<\0R\0/\0>\0",
        b"<R T=\"\x1b$Bsheet1.xml\"/>",
        "<R Target=\"caf\u{e9}.xml\"/>".as_bytes(),
    ] {
        assert!(!add_targets(rels, &wanted, &mut HashSet::new()), "{rels:?}");
    }
}

/// `bytes` rewritten with `edit` applied to the text of part `name`.
pub(super) fn edited(bytes: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    use std::io::{Read, Write};
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut part = archive.by_index(index).unwrap();
        let mut content = Vec::new();
        part.read_to_end(&mut content).unwrap();
        let part_name = part.name().unwrap().into_owned();
        if part_name == name {
            content = edit(std::str::from_utf8(&content).unwrap()).into_bytes();
        }
        out.start_file(part_name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&content).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// When the sheet relationships cannot be read plainly, every entry is scanned.
#[test]
fn workbook_check_scans_every_entry_when_targets_are_unclear() {
    let bytes = padded_workbook(&[("xl/media/image1.png", 128 << 10)]);
    let (_dir, path) = saved(&bytes);
    check_workbook(&path, SMALL).unwrap();

    let bytes = edited(&bytes, "xl/_rels/workbook.xml.rels", |rels| {
        rels.replace("</Relationships>", "<!-- &amp; --></Relationships>")
    });
    let (_dir, path) = saved(&bytes);
    assert_eq!(sheet_names(&path).unwrap(), ["Sheet1"]);
    assert_too_large(check_workbook(&path, SMALL));
}

/// Review P1: a header over 255 bytes would be re-hashed throughout DuckDB's binder, so the
/// column takes its letter instead (Rust only, a parity gap noted in ledger L39).
#[test]
fn header_names_over_255_bytes_fall_back_to_the_column_letter() {
    let longest = "y".repeat(255);
    let (columns, cells) = stage(|sheet| {
        write_strings(sheet, 0, &[&longest, &"z".repeat(256), "B", "x"]);
        write_strings(sheet, 1, &["a", "b", "c", "d"]);
    });
    assert_eq!(names(&columns), [longest.as_str(), "B", "B_2", "x"]);
    assert_eq!(cells, [text_row(&["a", "b", "c", "d"])]);
}

/// Recheck N2: a relationships part has its own 1 MiB limit, well under the part budget.
#[test]
fn workbook_check_limits_relationships_to_one_mib() {
    for rels in ["_rels/.rels", "xl/_rels/workbook.xml.rels"] {
        let (_dir, path) = saved(&padded_workbook(&[(rels, MIB / 2)]));
        check_workbook(&path, BUDGET).unwrap();

        let (_dir, path) = saved(&padded_workbook(&[(rels, 2 * MIB)]));
        assert_too_large(check_workbook(&path, BUDGET));
        assert_too_large(sheet_names(&path).map(drop));
    }
}

/// Recheck N3: listing sheet names opens no sheet, so it skips the sheet pass; importing the
/// sheet still runs it.
#[test]
fn workbook_check_lists_sheets_without_scanning_them() {
    let (_dir, path) = saved(&workbook("xl/", &big_cell(2 << 20), &[]));

    assert_eq!(sheet_names(&path).unwrap(), ["Sheet1"]);
    let conn = Connection::open_in_memory().unwrap();
    assert_too_large(stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).map(drop));
}

/// Review P1-b (recheck 2): calamine reserves room for `uniqueCount` strings before it reads one,
/// and a failed allocation aborts the process, so the check bounds the count by what the part
/// could hold: at least 5 bytes, `<si/>`, a string. calamine is never called here.
#[test]
fn workbook_check_rejects_more_unique_strings_than_the_part_could_hold() {
    let with_count = |count: &str| {
        saved(&edited(&padded_workbook(&[]), SHARED_STRINGS, |sst| {
            sst.replace("uniqueCount=\"2\"", &format!("uniqueCount={count}"))
        }))
    };
    let (_dir, path) = with_count("\"288230376151711744\"");
    assert!(
        std::fs::metadata(&path).unwrap().len() < 2 << 10,
        "a tiny file"
    );
    assert_too_large(check_workbook(&path, BUDGET));

    let most = SMALL.part / 5;
    let (_dir, path) = with_count(&format!("\"{most}\""));
    check_workbook(&path, SMALL).unwrap();
    for over in [
        format!("\"{}\"", most + 1),
        format!("'{}'", most + 1),
        "\"99999999999999999999999\"".to_owned(),
        // Not plain digits, so it is unclear what calamine would reserve.
        "\"+5\"".to_owned(),
    ] {
        let (_dir, path) = with_count(&over);
        assert_too_large(check_workbook(&path, SMALL));
    }
}
