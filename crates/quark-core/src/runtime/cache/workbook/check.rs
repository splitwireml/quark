//! The inflation budget and event cap a workbook must pass before calamine opens it (SEC-3).

use std::collections::HashSet;
use std::io::{self, BufReader, Read, Seek};
#[cfg(test)]
use std::{fs::File, path::Path};

use anyhow::Result;
use quick_xml::events::Event;

use super::cells::Cells;
pub(super) use super::parts::add_targets;
#[cfg(test)]
pub(super) use super::parts::is_whole_part;
use super::parts::{RELS, WHOLE_PARTS, WORKBOOK, entry, raw_basename, workbook_parts};
use super::runs::Runs;
use super::styles::Styles;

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

#[derive(Debug, thiserror::Error)]
#[error("Workbook is too large to open")]
pub(crate) struct WorkbookTooLarge;

/// An OLE compound file: a legacy `.xls` or a password-protected workbook. Calamine parses these
/// before the zip and loops without bound on a crafted OLE/zip polyglot (ledger L44).
#[derive(Debug, thiserror::Error)]
#[error("Password-protected or legacy (.xls) workbooks aren't supported")]
pub(crate) struct WorkbookUnsupported;

/// The deepest nesting any part may hold. quick-xml keeps every open tag's name, and a sheet has
/// no size cap, so deep nesting would grow without bound; a real worksheet nests about 7 deep.
const MAX_DEPTH: u32 = 1_000;

/// The longest element name any part may hold. The depth cap bounds how many names quick-xml
/// keeps open, this bounds each one, so the open-tag stack stays near 1 MiB; the longest name in
/// real OOXML is about 30 bytes (`x14:conditionalFormattings`, recheck N1b, ledger L73).
pub(super) const MAX_NAME: usize = 1 << 10;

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
    let books = workbook_parts(&mut archive, budget)?;
    let is_whole = |name: &str| {
        WHOLE_PARTS.contains(&name)
            || books.contains(name)
            || name
                .strip_suffix(".rels")
                .is_some_and(|book| books.contains(book))
    };
    let wanted: HashSet<String> = archive
        .file_names_raw()
        .map(raw_basename)
        .filter(|name| !is_whole(name))
        .collect();
    let mut sheets = HashSet::new();
    let mut is_clear = true;
    let mut total_left = budget.total;
    for index in 0..archive.len() {
        let part = entry(&mut archive, index)?;
        let name = raw_basename(part.name_raw());
        if !is_whole(&name) {
            continue;
        }
        let mut remaining = budget.part.min(total_left);
        if name.ends_with(".rels") {
            remaining = remaining.min(RELS);
        }
        if books.contains(&name) {
            remaining = remaining.min(WORKBOOK);
        }
        // Holds one workbook part's `.rels`, at most `RELS`, to read its targets.
        let is_book_rels = name
            .strip_suffix(".rels")
            .is_some_and(|book| books.contains(book));
        let mut rels = is_book_rels.then(Vec::new);
        let is_styles = name == "styles.xml";
        // Read one byte past the allowance to distinguish an exact fit from an overflow.
        let count = scan(
            part.take(remaining.saturating_add(1)),
            budget,
            rels.as_mut(),
            is_styles,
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
        let part = entry(&mut archive, index)?;
        let name = raw_basename(part.name_raw());
        // Media and embedded objects are never read, unless a relationship names them as a sheet.
        if !is_whole(&name) && (!is_clear || sheets.contains(&name)) {
            scan(part, budget, None, false)?;
        }
    }
    Ok(())
}
/// Inflates `part`, failing once one XML event in it, or one value calamine joins, spans more
/// than `budget.run` bytes, or, for `is_styles`, once the styles calamine builds from it could
/// take more than `budget.part`; keeps the bytes in `kept` when given, and returns how many it read.
pub(super) fn scan(
    part: impl Read,
    budget: Budget,
    kept: Option<&mut Vec<u8>>,
    is_styles: bool,
) -> Result<u64> {
    let mut tee = Tee {
        part,
        runs: Runs::new(budget.run),
        kept,
        count: 0,
        is_over: false,
    };
    let parsed = parse(&mut tee, budget, is_styles);
    if tee.is_over {
        return Err(WorkbookTooLarge.into());
    }
    parsed.map(|()| tee.count)
}

/// Reads `tee` with calamine's parser settings, so each element is the element calamine sees.
/// `Runs` sees every byte first, so the parser never buffers an event longer than `budget.run`.
fn parse(tee: &mut impl Read, budget: Budget, is_styles: bool) -> Result<()> {
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(tee));
    let config = xml.config_mut();
    config.check_end_names = false;
    config.trim_text(false);
    config.check_comments = false;
    config.expand_empty_elements = true;
    // Each string takes at least 5 bytes, `<si/>`, so no part holds more than `part / 5`.
    let mut cells = Cells::new(budget.run, budget.part / 5);
    let mut styles = Styles::default();
    let mut depth = 0_u32;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let start = xml.buffer_position();
        match xml.read_event_into(&mut buf) {
            Ok(Event::Eof) => break,
            Ok(event) => {
                // quick-xml keeps the name of every open tag, even with `check_end_names` off.
                let name_len = match &event {
                    Event::Start(tag) => {
                        depth += 1;
                        tag.name().as_ref().len()
                    }
                    Event::Empty(tag) => tag.name().as_ref().len(),
                    Event::End(tag) => {
                        depth = depth.saturating_sub(1);
                        tag.name().as_ref().len()
                    }
                    _ => 0,
                };
                if depth > MAX_DEPTH || name_len > MAX_NAME {
                    return Err(WorkbookTooLarge.into());
                }
                let len = xml.buffer_position() - start;
                cells.see(&event, len)?;
                styles.see(&event, len);
            }
            // calamine stops at the same error, so it joins nothing after it; still count the rest.
            Err(_) => {
                io::copy(xml.get_mut(), &mut io::sink())?;
                break;
            }
        }
    }
    if is_styles && styles.bytes() > budget.part {
        return Err(WorkbookTooLarge.into());
    }
    Ok(())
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
