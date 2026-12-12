//! Measures each value calamine joins from many events, following its readers step for step.

use anyhow::Result;
use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesStart, Event};

use super::WorkbookTooLarge;
use super::strings::{Shared, Text};

/// Measures what calamine joins into one value (ledger L41, L42): every text, CDATA, comment and
/// processing instruction inside one cell or shared string, plus every tag inside the `<t>`, `<v>`
/// or `<f>` whose content it reads. Rich-text markup outside `<t>` is not counted.
///
/// It follows calamine 0.39.0 step for step rather than by the shape of the XML: its worksheet
/// reader (`XlsxCellReader::new`, `next_cell`, `read_value`) and its shared strings reader
/// (`read_shared_strings`), both over every part, since a relationship can make any part a sheet.
/// So it is in a cell or a string exactly when calamine is, and a count only restarts when
/// calamine's does. Revisit on a calamine bump (SEC-10).
pub(super) struct Cells {
    cap: u64,
    /// The most strings `<sst uniqueCount>` may announce.
    most_strings: u64,
    sheet: Sheet,
    in_sheet: u64,
    shared: Shared,
    in_shared: u64,
}

impl Cells {
    pub(super) fn new(cap: u64, most_strings: u64) -> Self {
        Self {
            cap,
            most_strings,
            sheet: Sheet::Head,
            in_sheet: 0,
            shared: Shared::Head,
            in_shared: 0,
        }
    }

    /// Takes the next event, `len` bytes of the part, failing once one value spans more than
    /// `cap`, or where calamine's reading is unclear.
    pub(super) fn see(&mut self, event: &Event<'_>, len: u64) -> Result<()> {
        let is_tag = matches!(event, Event::Start(_) | Event::End(_) | Event::Empty(_));
        let counts = |value: Option<bool>| value.is_some_and(|is_in_value| !is_tag || is_in_value);
        if counts(self.sheet.value()) {
            self.in_sheet += len;
        }
        if counts(self.shared.value()) {
            self.in_shared += len;
        }
        if self.in_sheet.max(self.in_shared) > self.cap {
            return Err(WorkbookTooLarge.into());
        }
        self.sheet.see(event)?;
        self.shared.see(event, self.most_strings)?;
        if self.sheet.value().is_none() {
            self.in_sheet = 0;
        }
        if self.shared.value().is_none() {
            self.in_shared = 0;
        }
        Ok(())
    }
}

/// Where calamine's worksheet reader is.
enum Sheet {
    /// Before `<sheetData>`.
    Head,
    /// Between cells.
    Rows,
    /// In a `<c>`.
    Cell(Child),
    /// Past `</sheetData>`, or past an error: calamine reads no further.
    Done,
}

/// The child of a cell calamine is reading.
enum Child {
    None,
    /// An `<f>` or `<v>`, by exact name. calamine reads to the first end tag of that name, or, for
    /// some, to the one that matches it when the name nests. A nested start tag of that name is
    /// refused, so the two agree.
    Value(String),
    /// An `<is>`.
    Text(Text),
}

impl Sheet {
    /// While calamine is in a cell, whether it keeps a tag's bytes.
    fn value(&self) -> Option<bool> {
        match self {
            Self::Cell(Child::None) => Some(false),
            Self::Cell(Child::Value(_)) => Some(true),
            Self::Cell(Child::Text(text)) => Some(text.run.is_some()),
            Self::Head | Self::Rows | Self::Done => None,
        }
    }

    fn see(&mut self, event: &Event<'_>) -> Result<()> {
        *self = match (std::mem::replace(self, Self::Done), event) {
            (Self::Head, Event::Start(tag)) if tag.local_name().as_ref() == "sheetData" => {
                Self::Rows
            }
            (Self::Head, Event::Start(tag)) if tag.local_name().as_ref() == "dimension" => {
                if let Some(reference) = attribute(tag, "ref")? {
                    let ends = reference
                        .value
                        .as_bytes()
                        .split(|byte| *byte == b':')
                        .map(check_reference)
                        .collect::<Result<Vec<_>>>()?;
                    // calamine 0.36 subtracted the start from the end unchecked; 0.39 orders the
                    // corners, but a reversed range still has no place in a real workbook.
                    if let [(start_column, start_row), (end_column, end_row)] = ends[..]
                        && (end_column < start_column || end_row < start_row)
                    {
                        return Err(WorkbookTooLarge.into());
                    }
                }
                Self::Head
            }
            (Self::Rows, Event::Start(tag)) if tag.local_name().as_ref() == "row" => {
                if let Some(reference) = attribute(tag, "r")? {
                    check_reference(reference.value.as_bytes())?;
                }
                Self::Rows
            }
            (Self::Rows, Event::Start(tag)) if tag.local_name().as_ref() == "c" => {
                if let Some(reference) = attribute(tag, "r")? {
                    check_reference(reference.value.as_bytes())?;
                }
                Self::Cell(Child::None)
            }
            (Self::Rows, Event::End(tag)) if tag.local_name().as_ref() == "sheetData" => Self::Done,
            (Self::Cell(Child::None), Event::Start(tag)) => {
                let name = tag.name().as_ref().to_owned();
                match tag.local_name().as_ref() {
                    "is" => Self::Cell(Child::Text(Text::new(name))),
                    "v" | "f" => Self::Cell(Child::Value(name)),
                    // calamine fails: "Expecting 'v, f, or is' node".
                    _ => Self::Done,
                }
            }
            (Self::Cell(Child::None), Event::End(tag)) if tag.local_name().as_ref() == "c" => {
                Self::Rows
            }
            (Self::Cell(Child::Value(name)), Event::Start(tag))
                if tag.name().as_ref() == name.as_str() =>
            {
                return Err(WorkbookTooLarge.into());
            }
            (Self::Cell(Child::Value(name)), Event::End(tag))
                if tag.name().as_ref() == name.as_str() =>
            {
                Self::Cell(Child::None)
            }
            (Self::Cell(Child::Text(mut text)), event) => {
                if text.see(event) {
                    Self::Cell(Child::None)
                } else {
                    Self::Cell(Child::Text(text))
                }
            }
            (state, _) => state,
        };
        Ok(())
    }
}

/// The attribute `name` of `tag`, failing on any duplicated attribute (recheck N2): quick-xml's
/// lookup stops at the first `r`, while calamine keeps the last, so a second one would go unchecked.
fn attribute<'a>(tag: &'a BytesStart<'_>, name: &str) -> Result<Option<Attribute<'a>>> {
    let mut found = None;
    for attribute in tag.attributes() {
        let attribute = attribute?;
        if attribute.key.as_ref() == name {
            found = Some(attribute);
        }
    }
    Ok(found)
}

/// Calamine 0.36.1 used unchecked arithmetic for A1 references (SEC-18): base 26 for the letters,
/// base 10 for the digits. 0.39.0 refuses references past the grid; the check still reads the raw
/// attribute bytes before calamine can overflow or allocate a wide sheet, and return the 1-based (column, row), 0 for a part that is missing.
/// A column past `XFD` and a row of 0 or past 1,048,576 are refused.
fn check_reference(reference: &[u8]) -> Result<(u32, u32)> {
    let letters = reference
        .iter()
        .take_while(|byte| byte.is_ascii_alphabetic())
        .count();
    let (letters, rest) = reference.split_at(letters);
    let digits = &rest[..rest.iter().take_while(|byte| byte.is_ascii_digit()).count()];
    let column = number(
        letters,
        26,
        |byte| byte.to_ascii_uppercase() - b'A' + 1,
        16_384,
    )?;
    let row = number(digits, 10, |byte| byte - b'0', 1_048_576)?;
    if !digits.is_empty() && row == 0 {
        return Err(WorkbookTooLarge.into());
    }
    Ok((column, row))
}

/// `digits` in `base`, failing past `most`.
fn number(digits: &[u8], base: u32, digit: impl Fn(u8) -> u8, most: u32) -> Result<u32> {
    let mut value = 0u32;
    for byte in digits {
        value = value
            .checked_mul(base)
            .and_then(|value| value.checked_add(u32::from(digit(*byte))))
            .filter(|value| *value <= most)
            .ok_or(WorkbookTooLarge)?;
    }
    Ok(value)
}
