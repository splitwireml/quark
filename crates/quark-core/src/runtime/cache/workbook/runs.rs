//! Measures XML the way calamine buffers it, one event at a time.

use anyhow::Result;

use super::WorkbookTooLarge;

/// Where quick-xml 0.42, as calamine drives it, is within one event. It delimits events as 0.41
/// did, and also refuses an event that isn't UTF-8, which calamine and the check both stop at.
#[derive(Clone, Copy)]
enum At {
    Text,
    /// Just after `<`.
    Open,
    /// Just after `<!`.
    Bang,
    /// In a tag, inside the quote it holds if any: `>` ends a tag only outside quotes.
    Tag(Option<u8>),
    /// In `<?…?>`; true after a `?`.
    Pi(bool),
    /// In `<!-…-->`, after this many `-`.
    Comment(u8),
    /// In `<![…]]>`, after this many `]`.
    CData(u8),
}

/// Measures each event the way quick-xml delimits it, so no event calamine buffers is longer.
pub(super) struct Runs {
    cap: u64,
    len: u64,
    at: At,
}

impl Runs {
    pub(super) fn new(cap: u64) -> Self {
        Self {
            cap,
            len: 0,
            at: At::Text,
        }
    }

    pub(super) fn feed(&mut self, bytes: &[u8]) -> Result<()> {
        for &byte in bytes {
            self.len += 1;
            if self.len > self.cap {
                return Err(WorkbookTooLarge.into());
            }
            self.at = match (self.at, byte) {
                (At::Text, b'<') => {
                    self.len = 1;
                    At::Open
                }
                (At::Text, _) => At::Text,
                (At::Open, b'!') => At::Bang,
                (At::Open, b'?') => At::Pi(true),
                (At::Bang, b'-') => At::Comment(1),
                (At::Bang, b'[') => At::CData(0),
                // `<!DOCTYPE` has no place in a workbook part, and quick-xml rejects any other `<!`.
                (At::Bang, _) => return Err(WorkbookTooLarge.into()),
                // quick-xml ends a comment at the first `-->` from `<!---->` on.
                (At::Comment(dashes), b'>') if dashes >= 2 && self.len >= 7 => self.end(),
                (At::Comment(dashes), b'-') => At::Comment(dashes.saturating_add(1)),
                (At::Comment(_), _) => At::Comment(0),
                (At::CData(brackets), b'>') if brackets >= 2 => self.end(),
                (At::CData(brackets), b']') => At::CData(brackets.saturating_add(1)),
                (At::CData(_), _) => At::CData(0),
                (At::Pi(true), b'>') => self.end(),
                (At::Pi(_), _) => At::Pi(byte == b'?'),
                (At::Open | At::Tag(None), b'>') => self.end(),
                (At::Open | At::Tag(None), b'"' | b'\'') => At::Tag(Some(byte)),
                (At::Tag(Some(quote)), _) if byte == quote => At::Tag(None),
                (At::Open, _) => At::Tag(None),
                (At::Tag(quote), _) => At::Tag(quote),
            };
        }
        Ok(())
    }

    fn end(&mut self) -> At {
        self.len = 0;
        At::Text
    }
}
