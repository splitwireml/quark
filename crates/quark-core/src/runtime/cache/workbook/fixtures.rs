//! Workbooks written part by part with `zip::ZipWriter`, so a test can inflate any one part.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) const SHARED_STRINGS: &str = "xl/sharedStrings.xml";
pub(crate) const STYLES: &str = "xl/styles.xml";
pub(crate) const SHEET: &str = "xl/worksheets/sheet1.xml";

/// Sheet data whose cell A1 is the shared string `name`.
pub(crate) const ROWS: &str = "<row r=\"1\"><c r=\"A1\" t=\"s\"><v>1</v></c></row>";

/// A valid one-sheet workbook in `xl/`, deflated. Each `(part, bytes)` in `padding` adds XML
/// comments totalling that many `A`s inside the part's root element; cell A1 of `Sheet1` is the
/// short shared string `name`.
pub(crate) fn padded_workbook(padding: &[(&str, u64)]) -> Vec<u8> {
    workbook("xl/", ROWS, padding)
}

/// Like [`padded_workbook`], with the workbook part, its relationships, shared strings, styles and
/// `worksheets/sheet1.xml` in `dir`, where `_rels/.rels` points, and `rows` as the sheet data of
/// `Sheet1`. A `padding` name that is none of those parts adds an entry of that many `A`s.
pub(crate) fn workbook(dir: &str, rows: &str, padding: &[(&str, u64)]) -> Vec<u8> {
    let parts = [
        (
            "[Content_Types].xml".to_owned(),
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>".to_owned(),
            "</Types>",
        ),
        (
            "_rels/.rels".to_owned(),
            format!("<Relationships xmlns=\"{RELS}\"><Relationship Id=\"rId1\" Type=\"{DOC}/officeDocument\" Target=\"{dir}workbook.xml\"/>"),
            "</Relationships>",
        ),
        (
            format!("{dir}workbook.xml"),
            format!("<workbook xmlns=\"{MAIN}\" xmlns:r=\"{DOC}\"><sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets>"),
            "</workbook>",
        ),
        (
            format!("{dir}_rels/workbook.xml.rels"),
            format!("<Relationships xmlns=\"{RELS}\"><Relationship Id=\"rId1\" Type=\"{DOC}/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"{DOC}/sharedStrings\" Target=\"sharedStrings.xml\"/><Relationship Id=\"rId3\" Type=\"{DOC}/styles\" Target=\"styles.xml\"/>"),
            "</Relationships>",
        ),
        (
            format!("{dir}worksheets/sheet1.xml"),
            format!("<worksheet xmlns=\"{MAIN}\"><sheetData>{rows}</sheetData>"),
            "</worksheet>",
        ),
        (
            format!("{dir}sharedStrings.xml"),
            format!("<sst xmlns=\"{MAIN}\" count=\"2\" uniqueCount=\"2\"><si><t>unused</t></si><si><t>name</t></si>"),
            "</sst>",
        ),
        (format!("{dir}styles.xml"), format!("<styleSheet xmlns=\"{MAIN}\">"), "</styleSheet>"),
    ];
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let padding_of = |name: &str| {
        padding
            .iter()
            .find(|(part, _)| *part == name)
            .map(|&(_, bytes)| bytes)
    };
    for (name, head, tail) in &parts {
        zip.start_file(name.as_str(), options).unwrap();
        zip.write_all(head.as_bytes()).unwrap();
        let mut left = padding_of(name).unwrap_or(0);
        // Short comments, so the padding counts against the budget and not against the run cap.
        while left > 0 {
            let take = left.min(COMMENT);
            zip.write_all(b"<!--").unwrap();
            write_as(&mut zip, take);
            zip.write_all(b"-->").unwrap();
            left -= take;
        }
        zip.write_all(tail.as_bytes()).unwrap();
    }
    for &(name, bytes) in padding {
        if parts.iter().all(|(part, _, _)| part != name) {
            zip.start_file(name, options).unwrap();
            write_as(&mut zip, bytes);
        }
    }
    zip.finish().unwrap().into_inner()
}

const COMMENT: u64 = 16 << 10;

fn write_as(out: &mut impl Write, mut count: u64) {
    let chunk = [b'A'; 1 << 16];
    while count > 0 {
        let take = count.min(chunk.len() as u64);
        out.write_all(&chunk[..take as usize]).unwrap();
        count -= take;
    }
}

/// Rewrites the uncompressed size `part` declares, in its local header and its central directory
/// entry, as a crafted file would to slip past a check that trusts the declared sizes.
pub(crate) fn understate_size(bytes: &mut [u8], part: &str, size: u32) {
    let name = part.as_bytes();
    let mut patched = 0;
    for at in 0..bytes.len().saturating_sub(name.len()) {
        if &bytes[at..at + name.len()] != name {
            continue;
        }
        let field = match at.checked_sub(46) {
            Some(start) if bytes[start..start + 4] == *b"PK\x01\x02" => start + 24,
            _ => match at.checked_sub(30) {
                Some(start) if bytes[start..start + 4] == *b"PK\x03\x04" => start + 22,
                _ => continue,
            },
        };
        bytes[field..field + 4].copy_from_slice(&size.to_le_bytes());
        patched += 1;
    }
    assert_eq!(
        patched, 2,
        "{part} has one local header and one directory entry"
    );
}

/// A whole import's cell-text budget, for staging one sheet on its own.
pub(crate) fn whole_budget() -> u64 {
    super::CELL_TEXT
}
