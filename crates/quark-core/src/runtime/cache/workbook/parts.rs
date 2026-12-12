//! Which zip entries calamine 0.39 parses whole, found the way it finds them.

use std::collections::HashSet;
use std::io::{Read, Seek};

use anyhow::Result;
use quick_xml::events::Event;

use super::WorkbookTooLarge;
use super::check::{Budget, scan};

/// The most a relationships part may inflate to (ledger L41): a real one is a few KiB, and the
/// check holds `workbook.xml.rels` whole to read its targets.
pub(super) const RELS: u64 = 1 << 20;

/// The most all `.rels` parts together may inflate to while the check looks for the workbook
/// part, before the whole-part loop charges the total budget: a real package has a few KiB.
pub(super) const ALL_RELS: u64 = 4 << 20;

/// The most `workbook.xml` may inflate to (ledger L43): a real one is KB to a few MB, and calamine
/// joins its `definedName` text whole.
pub(super) const WORKBOOK: u64 = 16 << 20;

/// Basenames of the parts calamine 0.39.0 reads whole, in whatever folder `_rels/.rels` puts them.
/// Since 0.38 `_rels/.rels` also names the workbook part, so `check` adds that name and its
/// `.rels` too. Revisit on a calamine bump (SEC-10), or if its `picture` feature, which reads
/// `xl/media`, is on.
pub(super) const WHOLE_PARTS: [&str; 6] = [
    ".rels",
    "workbook.xml.rels",
    "workbook.xml",
    "sharedstrings.xml",
    "styles.xml",
    // Read for its colors before the styles, since calamine 0.38.
    "theme1.xml",
];

/// The workbook part calamine reads when `_rels/.rels` names none.
const WORKBOOK_PART: &str = "workbook.xml";

/// The last segment of an entry name as calamine looks names up: `\` read as `/`, ASCII lowercased.
pub(super) fn basename(name: &str) -> String {
    let name = name.replace('\\', "/").to_ascii_lowercase();
    name.rsplit('/').next().unwrap_or_default().to_owned()
}

/// [`basename`] of a raw entry name. calamine 0.39 matches names as bytes, so a name that isn't
/// UTF-8 matches no part it reads; read lossily, it matches none here either.
pub(super) fn raw_basename(name: &[u8]) -> String {
    basename(&String::from_utf8_lossy(name))
}

/// Opens entry `index` as calamine 0.39 does: refused when its local header disagrees with the
/// central directory, so both read the same bytes.
pub(super) fn entry<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    index: usize,
) -> zip::result::ZipResult<zip::read::ZipFile<'_, R>> {
    archive.by_index_with_options(
        index,
        zip::read::ZipReadOptions::new().enforce_header_consistency(true),
    )
}

#[cfg(test)]
pub(super) fn is_whole_part(name: &str) -> bool {
    WHOLE_PARTS.contains(&basename(name).as_str())
}

/// The basenames of every part a `.rels` names as the workbook (its `officeDocument`
/// relationship), plus `workbook.xml`, which calamine 0.39 reads when none is named. Every `.rels`
/// is read, not only the root one calamine reads, and every value of such a relationship counts.
pub(super) fn workbook_parts<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    budget: Budget,
) -> Result<HashSet<String>> {
    let mut books = HashSet::from([WORKBOOK_PART.to_owned()]);
    let mut left = ALL_RELS;
    for index in 0..archive.len() {
        let part = entry(archive, index)?;
        if raw_basename(part.name_raw()) != ".rels" {
            continue;
        }
        let mut rels = Vec::new();
        let allowed = RELS.min(left);
        let read = scan(part.take(allowed + 1), budget, Some(&mut rels), false)?;
        if read > allowed {
            return Err(WorkbookTooLarge.into());
        }
        left -= read;
        add_workbook_parts(&rels, &mut books)?;
    }
    Ok(books)
}

/// Adds the last path segment of each value of each `Relationship` in `rels` that has a value
/// ending in `/relationships/officeDocument`, unescaped as calamine decodes its `Target`.
fn add_workbook_parts(rels: &[u8], books: &mut HashSet<String>) -> Result<()> {
    let mut xml = quick_xml::Reader::from_reader(rels);
    let config = xml.config_mut();
    config.check_end_names = false;
    config.trim_text(false);
    config.check_comments = false;
    config.expand_empty_elements = true;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match xml.read_event_into(&mut buf) {
            Ok(Event::Eof) => return Ok(()),
            Ok(Event::Start(tag)) if tag.local_name().as_ref() == "Relationship" => {
                // A malformed attribute fails the check: calamine may read past it differently.
                let values = tag
                    .attributes()
                    .map(|attribute| Ok(attribute?.value.into_owned()))
                    .collect::<Result<Vec<_>>>()?;
                if values
                    .iter()
                    .any(|value| value.ends_with("/relationships/officeDocument"))
                {
                    for value in values {
                        let target = quick_xml::escape::unescape(&value)?;
                        let book = basename(&target);
                        if !book.is_empty() {
                            books.insert(book);
                        }
                    }
                }
            }
            Ok(_) => {}
            // calamine stops at the same error and opens nothing.
            Err(_) => return Ok(()),
        }
    }
}

/// Adds to `named` each name in `wanted` that is the last path segment, lowercased, of a quoted
/// value in `rels`. Every sheet calamine resolves through these relationships is then in `named`.
/// False when calamine may decode the values to something other than their raw bytes: an
/// entity, a byte outside printable ASCII, or an encoding other than UTF-8.
pub(super) fn add_targets(
    rels: &[u8],
    wanted: &HashSet<String>,
    named: &mut HashSet<String>,
) -> bool {
    let rels = rels.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(rels);
    let is_plain = |byte: &u8| matches!(byte, b' '..=b'~' | b'\t' | b'\n' | b'\r') && *byte != b'&';
    if !rels.iter().all(is_plain) {
        return false;
    }
    let text = rels.to_ascii_lowercase();
    let label = b"encoding";
    let declared = text
        .windows(label.len())
        .enumerate()
        .filter(|(_, at)| at == label);
    for (at, _) in declared {
        let rest = &text[at + label.len()..];
        if !(rest.starts_with(b"=\"utf-8\"") || rest.starts_with(b"='utf-8'")) {
            return false;
        }
    }
    for quote in *b"\"'" {
        for value in text.split(|&byte| byte == quote) {
            let last = value.rsplit(|&byte| byte == b'/' || byte == b'\\').next();
            // Plain ASCII, so always UTF-8.
            if let Some(Ok(last)) = last.map(std::str::from_utf8)
                && wanted.contains(last)
            {
                named.insert(last.to_owned());
            }
        }
    }
    true
}
