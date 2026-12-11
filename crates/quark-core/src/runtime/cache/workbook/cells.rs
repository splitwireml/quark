//! Measures each value calamine joins from many events, following its readers step for step.

use anyhow::Result;
use quick_xml::events::Event;

use super::WorkbookTooLarge;
use super::strings::{Shared, Text};

/// Measures what calamine joins into one value (ledger L41, L42): every text, CDATA, comment and
/// processing instruction inside one cell or shared string, plus every tag inside the `<t>`, `<v>`
/// or `<f>` whose content it reads. Rich-text markup outside `<t>` is not counted.
///
/// It follows calamine 0.36.1 step for step rather than by the shape of the XML: its worksheet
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
    Value(Vec<u8>),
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
            (Self::Head, Event::Start(tag)) if tag.local_name().as_ref() == b"sheetData" => {
                Self::Rows
            }
            (Self::Rows, Event::Start(tag)) if tag.local_name().as_ref() == b"c" => {
                Self::Cell(Child::None)
            }
            (Self::Rows, Event::End(tag)) if tag.local_name().as_ref() == b"sheetData" => {
                Self::Done
            }
            (Self::Cell(Child::None), Event::Start(tag)) => {
                let name = tag.name().as_ref().to_vec();
                match tag.local_name().as_ref() {
                    b"is" => Self::Cell(Child::Text(Text::new(name))),
                    b"v" | b"f" => Self::Cell(Child::Value(name)),
                    // calamine fails: "Expecting 'v, f, or is' node".
                    _ => Self::Done,
                }
            }
            (Self::Cell(Child::None), Event::End(tag)) if tag.local_name().as_ref() == b"c" => {
                Self::Rows
            }
            (Self::Cell(Child::Value(name)), Event::Start(tag)) if tag.name().as_ref() == name => {
                return Err(WorkbookTooLarge.into());
            }
            (Self::Cell(Child::Value(name)), Event::End(tag)) if tag.name().as_ref() == name => {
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
