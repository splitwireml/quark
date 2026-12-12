//! The styles calamine 0.39 builds from `styles.xml`, bounded before it builds them.

use quick_xml::events::Event;

/// The most bytes calamine 0.39 allocates to copy a built-in or unknown `numFmtId`'s format code:
/// its longest built-in code, for id 44, is 50 bytes, rounded up to the allocator's size class.
const BUILT_IN_CODE: u64 = 64;

/// Bounds the styles calamine 0.39 builds from `styles.xml`: one `Style` for each `<xf>`, each
/// holding a copy of its font's name and its number format's code. A small part of many `<xf>`
/// that share one long name or code would otherwise take gigabytes. Counts every `<xf>`, and the
/// longest `<name>` and `<numFmt>` tag, wherever they are.
#[derive(Default)]
pub(super) struct Styles {
    xfs: u64,
    longest_name: u64,
    longest_format: u64,
}

impl Styles {
    pub(super) fn see(&mut self, event: &Event<'_>, len: u64) {
        if let Event::Start(tag) = event {
            match tag.local_name().as_ref() {
                "xf" => self.xfs += 1,
                "name" => self.longest_name = self.longest_name.max(len),
                "numFmt" => self.longest_format = self.longest_format.max(len),
                _ => {}
            }
        }
    }

    /// At most what calamine keeps for these styles: each `Style`, plus its cell format and copies,
    /// and the built-in code it copies for an `<xf>` with no `<numFmt>`. In
    /// footprint, `Vec<Style>` growth roughly doubles this.
    pub(super) fn bytes(&self) -> u64 {
        let each = std::mem::size_of::<calamine::Style>() as u64 + 8 + BUILT_IN_CODE;
        self.xfs
            .saturating_mul(each + self.longest_name + self.longest_format)
    }
}
