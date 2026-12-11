//! SEC-3, ledger L41: calamine joins every event of a cell or shared string into one value, so
//! the run cap holds for each `<c>`, `<si>` and `<is>` as a whole.

use super::super::check::check_workbook;
use super::super::fixtures::{ROWS, SHARED_STRINGS, padded_workbook, workbook};
use super::budget::{SMALL, assert_too_large, edited, saved};
use super::*;

/// Sheet data with a header row and one data cell `A2` holding `inner`.
fn cell(attributes: &str, inner: &str) -> String {
    format!("{ROWS}<row r=\"2\"><c r=\"A2\"{attributes}>{inner}</c></row>")
}

/// `total` bytes of `A` in 8 KiB pieces, each passed through `wrap`: every piece is well under
/// the event cap.
fn pieces(total: usize, wrap: impl Fn(&str) -> String) -> String {
    let piece = "A".repeat(8 << 10);
    (0..total / piece.len()).map(|_| wrap(&piece)).collect()
}

/// One cell or shared string whose `total` bytes of text are split, each way calamine joins them
/// into one value, into events under the event cap.
fn split_values(total: usize) -> Vec<(&'static str, Vec<u8>)> {
    let inline = |inner: String| cell(" t=\"inlineStr\"", &format!("<is>{inner}</is>"));
    let sheet = |rows: String| workbook("xl/", &rows, &[]);
    let shared = pieces(total, |piece| format!("<r><t>{piece}</t></r>"));
    vec![
        (
            "comments",
            sheet(inline(format!(
                "<t>{}</t>",
                pieces(total, |p| format!("{p}<!---->"))
            ))),
        ),
        (
            "CDATA",
            sheet(inline(format!(
                "<t>{}</t>",
                pieces(total, |p| format!("<![CDATA[{p}]]>"))
            ))),
        ),
        (
            "processing instructions",
            sheet(inline(format!(
                "<t>{}</t>",
                pieces(total, |p| format!("{p}<?p?>"))
            ))),
        ),
        (
            "rich-text runs",
            sheet(inline(pieces(total, |p| format!("<r><t>{p}</t></r>")))),
        ),
        (
            "a str value",
            sheet(cell(
                " t=\"str\"",
                &format!("<v>{}</v>", pieces(total, |p| format!("{p}<!---->"))),
            )),
        ),
        (
            "tags inside <t>",
            sheet(inline(format!("<t>{}</t>", "<x/>".repeat(total / 4)))),
        ),
        (
            // Balanced, since quick-xml fails on an end tag with no start tag left open.
            "end tags calamine does not stop at",
            sheet(inline(format!(
                "<t>{}</t>",
                pieces(total, |p| format!("{p}</c></is></v><v><is><c>"))
            ))),
        ),
        (
            "a prefixed <t>",
            sheet(inline(format!(
                "<x:t>{}</x:t>",
                pieces(total, |p| format!("{p}</t><t>"))
            ))),
        ),
        (
            "a shared string",
            edited(&padded_workbook(&[]), SHARED_STRINGS, |sst| {
                sst.replace("<si><t>unused</t></si>", &format!("<si>{shared}</si>"))
            }),
        ),
    ]
}

/// Review P1, recheck: calamine joins every event of a cell into one value, so the cap holds for
/// the whole cell, however it is split (ledger L41).
#[test]
fn workbook_check_caps_each_cell_however_it_is_split() {
    let over = 2 * SMALL.run as usize;
    for (how, bytes) in split_values(over) {
        let (_dir, path) = saved(&bytes);
        let error = format!("{:#}", check_workbook(&path, SMALL).expect_err(how));
        assert!(
            error.contains("Workbook is too large to open"),
            "{how}: {error}"
        );
    }
    let under = SMALL.run as usize / 2;
    for (how, bytes) in split_values(under) {
        let (_dir, path) = saved(&bytes);
        check_workbook(&path, SMALL).unwrap_or_else(|error| panic!("{how}: {error:#}"));
        // Each split cell is one value to calamine, so the cap is not stricter than it.
        let conn = Connection::open_in_memory().unwrap();
        stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).unwrap();
        let length: i64 = conn
            .query_row(
                "SELECT coalesce(max(length(name)), 0) FROM Sheet1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let has_text = !matches!(how, "tags inside <t>" | "a shared string");
        assert_eq!(length as usize, if has_text { under } else { 0 }, "{how}");
    }
}

/// Rich-text formatting outside `<t>` is not text calamine keeps, so it does not count.
#[test]
fn workbook_check_does_not_count_rich_text_formatting() {
    let runs = "<r><rPr><b/><sz val=\"11\"/></rPr><t>x</t></r>".repeat(4 << 10);
    let rows = cell(" t=\"inlineStr\"", &format!("<is>{runs}</is>"));
    assert!(runs.len() as u64 > SMALL.run);
    let (_dir, path) = saved(&workbook("xl/", &rows, &[]));

    check_workbook(&path, SMALL).unwrap();
}

/// A cell exactly at the cap passes and one byte more fails; calamine reads the passing cell as
/// one value of all its pieces.
#[test]
fn workbook_check_accepts_a_cell_exactly_at_the_cap() {
    let at_cap = |extra: usize| {
        // The cap counts the text, the comments and `</t>`.
        let mut text = format!("{}<!---->", "A".repeat(8 << 10)).repeat(7);
        text += &"A".repeat(SMALL.run as usize - "</t>".len() - text.len() + extra);
        let rows = cell(" t=\"inlineStr\"", &format!("<is><t>{text}</t></is>"));
        saved(&workbook("xl/", &rows, &[]))
    };
    let (_dir, path) = at_cap(0);
    check_workbook(&path, SMALL).unwrap();
    let conn = Connection::open_in_memory().unwrap();
    stage_sheet(&conn, &path, "Sheet1", "Sheet1", &mut whole_budget()).unwrap();
    let length: i64 = conn
        .query_row("SELECT length(name) FROM Sheet1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        length,
        SMALL.run as i64 - 4 - 7 * 7,
        "calamine joins the pieces"
    );

    let (_dir, path) = at_cap(1);
    assert_too_large(check_workbook(&path, SMALL));
}

/// The length of each text value calamine returns from `Sheet1` of `path`, read without the check,
/// up to the first error. Each one is a value calamine joined in memory.
fn calamine_values(path: &std::path::Path) -> Vec<usize> {
    let Ok(mut book) = calamine::open_workbook::<Xlsx<_>, _>(path) else {
        return Vec::new();
    };
    let Ok(mut cells) = book.worksheet_cells_reader("Sheet1") else {
        return Vec::new();
    };
    let mut lengths = Vec::new();
    while let Ok(Some(cell)) = cells.next_cell() {
        match cell.get_value() {
            DataRef::String(text) | DataRef::DateTimeIso(text) => lengths.push(text.len()),
            DataRef::SharedString(text) => lengths.push(text.len()),
            _ => {}
        }
    }
    lengths
}

/// Markup before row 2's last `<v>`, which calamine joins whole. The first four threw the old scan
/// out of step with calamine (review P1-a, recheck 2); the last two would throw a scan out of step
/// that closed an `<f>` at `</c>`, or read a phonetic `<t>` as text.
const DESYNCS: [(&str, &str); 6] = [
    (
        "<f> swallowing </c>",
        "<c r=\"A2\" t=\"str\"><f></c></f><v>",
    ),
    ("<si> outside a cell", "<si><c r=\"A2\" t=\"str\"></si><v>"),
    ("<is> outside a cell", "<is><c r=\"A2\" t=\"str\"></is><v>"),
    ("a t=\"d\" cell", "<c r=\"A2\" t=\"d\"><f></c></f><v>"),
    (
        "<f> swallowing two </c>",
        "<c r=\"A2\" t=\"str\"><f></c></c></f><v>",
    ),
    (
        "</is> inside a phonetic <t>",
        "<c r=\"A2\" t=\"inlineStr\"><is><rPh><t></is></t></rPh></c><c r=\"B2\" t=\"str\"><v></is></c>",
    ),
];

#[test]
fn workbook_check_stays_in_step_with_calamine_through_formulas_and_stray_strings() {
    let over = 2 * SMALL.run as usize;
    for (how, prefix) in DESYNCS {
        let text = pieces(over, |piece| format!("{piece}<!---->"));
        let rows = format!("{ROWS}<row r=\"2\">{prefix}{text}</v></c></row>");
        let (_dir, path) = saved(&workbook("xl/", &rows, &[]));
        let longest = calamine_values(&path).into_iter().max().unwrap_or(0);
        assert_eq!(longest, over, "{how}: calamine joins the whole <v>");

        let error = format!("{:#}", check_workbook(&path, SMALL).expect_err(how));
        assert!(
            error.contains("Workbook is too large to open"),
            "{how}: {error}"
        );
    }
}

/// A deterministic xorshift generator, so each soup is the same on every run.
struct Seed(u64);

impl Seed {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }
}

/// Markup that moves calamine in or out of a cell, a value or a string, each with a weight that
/// keeps calamine reading long enough to join values: it stops at the first child of a cell other
/// than `<f>`, `<v>` or `<is>`. `None` is 8 KiB of text.
/// Markup calamine skips outside a cell and inside a cell's `<f>` or `<v>`, which threw earlier
/// scans out of step with it.
const STRAY: [&str; 19] = [
    "<c>",
    "</c>",
    "<c t=\"str\">",
    "<f>",
    "</f>",
    "<v>",
    "</v>",
    "<x:v>",
    "</x:v>",
    "<is>",
    "</is>",
    "<si>",
    "</si>",
    "<t>",
    "</t>",
    "<r>",
    "<rPh>",
    "</rPh>",
    "<!---->",
];
const CELLS: [&str; 4] = ["<c>", "<c t=\"str\">", "<c t=\"d\">", "<c t=\"inlineStr\">"];
const CHILDREN: [(&str, &str); 5] = [
    ("<f>", "</f>"),
    ("<v>", "</v>"),
    ("<x:v>", "</x:v>"),
    ("<is>", "</is>"),
    ("<is><t>", "</t></is>"),
];

/// Tag soup with `total` bytes of text in 8 KiB events.
struct Soup<'a> {
    seed: &'a mut Seed,
    out: String,
    open: usize,
    pieces: usize,
}

impl Soup<'_> {
    /// Adds `markup`, leaving out an end tag with no start tag open, since quick-xml, and so
    /// calamine, stops at one.
    fn push(&mut self, markup: &str) {
        for tag in markup.split_inclusive('>') {
            if tag.starts_with("</") {
                if self.open == 0 {
                    continue;
                }
                self.open -= 1;
            } else if !tag.starts_with("<!") {
                self.open += 1;
            }
            self.out += tag;
        }
    }

    fn strays(&mut self, most: usize) {
        for _ in 0..self.seed.below(most + 1) {
            let stray = STRAY[self.seed.below(STRAY.len())];
            self.push(stray);
        }
    }
}

/// Random cells, each with random children around random stretches of the text, and stray markup
/// between and inside them.
fn soup(seed: &mut Seed, total: usize) -> String {
    let text = "A".repeat(8 << 10);
    let pieces = total / text.len();
    let mut soup = Soup {
        seed,
        out: String::new(),
        open: 0,
        pieces,
    };
    while soup.pieces > 0 {
        soup.strays(2);
        let cell = CELLS[soup.seed.below(CELLS.len())];
        soup.push(cell);
        for _ in 0..=soup.seed.below(2) {
            let (open, close) = CHILDREN[soup.seed.below(CHILDREN.len())];
            soup.push(open);
            let most = soup.pieces.min(12);
            for _ in 0..soup.seed.below(most + 1) {
                soup.out += &text;
                soup.pieces -= 1;
                soup.strays(1);
            }
            soup.push(close);
            soup.strays(1);
        }
        soup.push("</c>");
    }
    soup.out + &"</z>".repeat(soup.open)
}

/// The differential check (ledger L42): whenever `check` accepts tag soup in a sheet or in the
/// shared strings, every value calamine returns is within the cap.
#[test]
fn workbook_check_never_passes_a_value_calamine_joins_past_the_cap() {
    let mut seed = Seed(0x5E_C3_20_23);
    let total = 2 * SMALL.run as usize;
    let references: String = (0..64)
        .map(|at| format!("<c t=\"s\"><v>{at}</v></c>"))
        .collect();
    let (mut accepted, mut over) = (0, 0);
    for case in 0..1536 {
        let soup = soup(&mut seed, total);
        let bytes = if case % 3 == 2 {
            let rows = format!("<row r=\"1\">{references}</row>");
            edited(&workbook("xl/", &rows, &[]), SHARED_STRINGS, |sst| {
                sst.replace("<si><t>unused</t></si><si><t>name</t></si>", &soup)
            })
        } else {
            workbook("xl/", &format!("{ROWS}<row r=\"2\">{soup}</row>"), &[])
        };
        let (_dir, path) = saved(&bytes);
        let longest = calamine_values(&path).into_iter().max().unwrap_or(0);
        over += usize::from(longest as u64 > SMALL.run);
        if check_workbook(&path, SMALL).is_ok() {
            accepted += 1;
            assert!(
                longest as u64 <= SMALL.run,
                "case {case}: calamine joined {longest} bytes from {soup}"
            );
        }
    }
    // The soup reaches values calamine joins past the cap, and workbooks the check accepts.
    assert!(over >= 4, "{over} values past the cap");
    assert!(accepted >= 16, "{accepted} accepted");
}
