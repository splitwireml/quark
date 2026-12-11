//! The inflation budget and event cap a workbook must pass before calamine opens it (SEC-3).

use std::collections::HashSet;
use std::io::{self, BufReader, Read, Seek};
#[cfg(test)]
use std::{fs::File, path::Path};

use anyhow::Result;
use quick_xml::events::Event;

use super::cells::Cells;
use super::runs::Runs;

/// What a workbook is checked against before calamine opens it (SEC-3, ledger L33 and L39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// The most any one part calamine reads whole may inflate to.
    pub part: u64,
    /// The most all those parts together may inflate to.
    pub total: u64,
    /// The most bytes one XML event, or one value calamine joins from many events, may span in
    /// any part calamine parses: calamine streams a sheet event by event but buffers each event
    /// and each cell value whole, then copies cell values several times.
    pub run: u64,
}

/// The budget every workbook upload and sheet import is checked against. Excel caps a cell at
/// 32,767 characters, so the run cap rejects nothing Excel writes.
pub const BUDGET: Budget = Budget {
    part: 256 << 20,
    total: 1 << 30,
    run: 1 << 20,
};

/// The most a relationships part may inflate to (ledger L41): a real one is a few KiB, and the
/// check holds `workbook.xml.rels` whole to read its targets.
const RELS: u64 = 1 << 20;

/// The most `workbook.xml` may inflate to (ledger L43): a real one is KB to a few MB, and calamine
/// joins its `definedName` text whole.
const WORKBOOK: u64 = 16 << 20;

/// Basenames of the parts calamine 0.36.1 reads whole, in whatever folder `_rels/.rels` puts them.
/// Revisit on a calamine bump (SEC-10), or if its `picture` feature, which reads `xl/media`, is on.
const WHOLE_PARTS: [&str; 5] = [
    ".rels",
    "workbook.xml.rels",
    "workbook.xml",
    "sharedstrings.xml",
    "styles.xml",
];

/// The last segment of an entry name as calamine looks names up: `\` read as `/`, ASCII lowercased.
pub(super) fn basename(name: &str) -> String {
    let name = name.replace('\\', "/").to_ascii_lowercase();
    name.rsplit('/').next().unwrap_or_default().to_owned()
}

pub(super) fn is_whole_part(name: &str) -> bool {
    WHOLE_PARTS.contains(&basename(name).as_str())
}

#[derive(Debug, thiserror::Error)]
#[error("Workbook is too large to open")]
pub(crate) struct WorkbookTooLarge;

/// An OLE compound file: a legacy `.xls` or a password-protected workbook. Calamine parses these
/// before the zip and loops without bound on a crafted OLE/zip polyglot (ledger L44).
#[derive(Debug, thiserror::Error)]
#[error("Password-protected or legacy (.xls) workbooks aren't supported")]
pub(crate) struct WorkbookUnsupported;

const OLE_SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

#[cfg(test)]
pub(super) fn check_workbook(path: &Path, budget: Budget) -> Result<()> {
    check(&mut BufReader::new(File::open(path)?), budget, true)
}

/// Fails with "Workbook is too large to open" when a part calamine reads whole inflates past
/// `budget`, counting the bytes actually inflated rather than the sizes the zip declares, or when
/// one XML event or one joined value in such a part or, with `with_sheets`, in a sheet runs past
/// `budget.run`. Listing sheet names opens no sheet, so it skips them (ledger L41).
pub(super) fn check(mut reader: impl Read + Seek, budget: Budget, with_sheets: bool) -> Result<()> {
    let mut head = Vec::new();
    (&mut reader).take(8).read_to_end(&mut head)?;
    if head == OLE_SIGNATURE {
        return Err(WorkbookUnsupported.into());
    }
    reader.rewind()?;
    let mut archive = zip::ZipArchive::new(reader)?;
    let wanted: HashSet<String> = archive
        .file_names()
        .filter(|name| !is_whole_part(name))
        .map(basename)
        .collect();
    let mut sheets = HashSet::new();
    let mut is_clear = true;
    let mut total_left = budget.total;
    for index in 0..archive.len() {
        let part = archive.by_index(index)?;
        let name = basename(part.name());
        if !WHOLE_PARTS.contains(&name.as_str()) {
            continue;
        }
        let mut remaining = budget.part.min(total_left);
        if name.ends_with(".rels") {
            remaining = remaining.min(RELS);
        }
        if name == "workbook.xml" {
            remaining = remaining.min(WORKBOOK);
        }
        // Holds one workbook.xml.rels, at most `RELS`, to read its targets.
        let mut rels = (name == "workbook.xml.rels").then(Vec::new);
        // Read one byte past the allowance to distinguish an exact fit from an overflow.
        let count = scan(
            part.take(remaining.saturating_add(1)),
            budget,
            rels.as_mut(),
        )?;
        if count > remaining {
            return Err(WorkbookTooLarge.into());
        }
        total_left -= count;
        if let Some(rels) = rels {
            is_clear &= add_targets(&rels, &wanted, &mut sheets);
        }
    }
    for index in (0..archive.len()).filter(|_| with_sheets) {
        let part = archive.by_index(index)?;
        let name = basename(part.name());
        // Media and embedded objects are never read, unless a relationship names them as a sheet.
        if !WHOLE_PARTS.contains(&name.as_str()) && (!is_clear || sheets.contains(&name)) {
            scan(part, budget, None)?;
        }
    }
    Ok(())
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

/// Inflates `part`, failing once one XML event in it, or one value calamine joins, spans more
/// than `budget.run` bytes; keeps the bytes in `kept` when given, and returns how many it read.
fn scan(part: impl Read, budget: Budget, kept: Option<&mut Vec<u8>>) -> Result<u64> {
    let mut tee = Tee {
        part,
        runs: Runs::new(budget.run),
        kept,
        count: 0,
        is_over: false,
    };
    let parsed = parse(&mut tee, budget);
    if tee.is_over {
        return Err(WorkbookTooLarge.into());
    }
    parsed.map(|()| tee.count)
}

/// Reads `tee` with calamine's parser settings, so each element is the element calamine sees.
/// `Runs` sees every byte first, so the parser never buffers an event longer than `budget.run`.
fn parse(tee: &mut impl Read, budget: Budget) -> Result<()> {
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(tee));
    let config = xml.config_mut();
    config.check_end_names = false;
    config.trim_text(false);
    config.check_comments = false;
    config.expand_empty_elements = true;
    // Each string takes at least 5 bytes, `<si/>`, so no part holds more than `part / 5`.
    let mut cells = Cells::new(budget.run, budget.part / 5);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let start = xml.buffer_position();
        match xml.read_event_into(&mut buf) {
            Ok(Event::Eof) => return Ok(()),
            Ok(event) => cells.see(&event, xml.buffer_position() - start)?,
            // calamine stops at the same error, so it joins nothing after it; still count the rest.
            Err(_) => {
                io::copy(xml.get_mut(), &mut io::sink())?;
                return Ok(());
            }
        }
    }
}

/// Passes a part's bytes through `Runs` and counts them before the parser sees them.
struct Tee<'a, R> {
    part: R,
    runs: Runs,
    kept: Option<&'a mut Vec<u8>>,
    count: u64,
    is_over: bool,
}

impl<R: Read> Read for Tee<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.part.read(buf)?;
        if self.runs.feed(&buf[..read]).is_err() {
            self.is_over = true;
            return Err(io::Error::other(WorkbookTooLarge));
        }
        if let Some(kept) = self.kept.as_deref_mut() {
            kept.extend_from_slice(&buf[..read]);
        }
        self.count += read as u64;
        Ok(read)
    }
}
