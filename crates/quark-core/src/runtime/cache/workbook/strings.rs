//! calamine's string readers: shared strings, and the `<si>` and `<is>` it joins into one value.

use anyhow::Result;
use quick_xml::events::{BytesStart, Event};

use super::WorkbookTooLarge;

/// Where calamine's shared strings reader is.
pub(super) enum Shared {
    /// Before `<sst>`.
    Head,
    /// Between strings.
    Strings,
    /// In an `<si>`.
    Text(Text),
    /// Past `</sst>`.
    Done,
}

impl Shared {
    /// While calamine is in a string, whether it keeps a tag's bytes.
    pub(super) fn value(&self) -> Option<bool> {
        match self {
            Self::Text(text) => Some(text.run.is_some()),
            Self::Head | Self::Strings | Self::Done => None,
        }
    }

    pub(super) fn see(&mut self, event: &Event<'_>, most_strings: u64) -> Result<()> {
        *self = match (std::mem::replace(self, Self::Done), event) {
            (Self::Head, Event::Start(tag)) if tag.local_name().as_ref() == "sst" => {
                if !announces_at_most(tag, most_strings) {
                    return Err(WorkbookTooLarge.into());
                }
                Self::Strings
            }
            (Self::Strings, Event::Start(tag)) if tag.local_name().as_ref() == "si" => {
                Self::Text(Text::new(tag.name().as_ref().to_owned()))
            }
            (Self::Strings, Event::End(tag)) if tag.local_name().as_ref() == "sst" => Self::Done,
            (Self::Text(mut text), event) => {
                if text.see(event) {
                    Self::Strings
                } else {
                    Self::Text(text)
                }
            }
            (state, _) => state,
        };
        Ok(())
    }
}

/// Review P1-b (recheck 2): calamine reserves room for `uniqueCount` strings before it reads one,
/// and a failed allocation aborts the process. True when every `uniqueCount` value in `sst` is
/// empty, or plain digits of at most `most`; any other value is unclear, so false.
fn announces_at_most(sst: &BytesStart<'_>, most: u64) -> bool {
    let raw = sst.attributes_raw().as_bytes();
    let key = b"uniqueCount";
    (0..raw.len())
        .filter(|&at| raw[at..].starts_with(key))
        .all(|at| {
            let rest = raw[at + key.len()..].trim_ascii_start();
            let Some(rest) = rest.strip_prefix(b"=") else {
                return true;
            };
            let Some((&quote, rest)) = rest.trim_ascii_start().split_first() else {
                return true;
            };
            if quote != b'"' && quote != b'\'' {
                return true;
            }
            let value = rest.split(|&byte| byte == quote).next().unwrap_or_default();
            value.iter().all(u8::is_ascii_digit)
                && value
                    .iter()
                    .try_fold(0u64, |count, &digit| {
                        count.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
                    })
                    .is_some_and(|count| count <= most)
        })
}

/// One `<si>` or `<is>` as calamine's `read_string_with_bufs` reads it.
pub(super) struct Text {
    /// The exact name of the end tag that ends it.
    closing: String,
    is_phonetic: bool,
    /// The open `<t>`, by exact name.
    pub(super) run: Option<String>,
}

impl Text {
    pub(super) fn new(closing: String) -> Self {
        Self {
            closing,
            is_phonetic: false,
            run: None,
        }
    }

    /// Takes the next event; true once the string ends.
    pub(super) fn see(&mut self, event: &Event<'_>) -> bool {
        if let Some(run) = &self.run {
            if matches!(event, Event::End(tag) if tag.name().as_ref() == run.as_str()) {
                self.run = None;
            }
            return false;
        }
        match event {
            Event::End(tag) if tag.name().as_ref() == self.closing.as_str() => return true,
            Event::Start(tag) if tag.local_name().as_ref() == "rPh" => self.is_phonetic = true,
            Event::End(tag) if tag.local_name().as_ref() == "rPh" => self.is_phonetic = false,
            Event::Start(tag) if tag.local_name().as_ref() == "t" && !self.is_phonetic => {
                self.run = Some(tag.name().as_ref().to_owned());
            }
            _ => {}
        }
        false
    }
}
