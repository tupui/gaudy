//! A4 pages of text and rules, written as a PDF. The fonts are three every
//! PDF reader brings, so the file embeds none, and its text is Western
//! European (`WinAnsiEncoding`).

use pdf_writer::{Content, Date, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
pub const LEFT: f32 = 42.0;
pub const RIGHT: f32 = WIDTH - LEFT;
const TOP: f32 = HEIGHT - 48.0;
/// The footer stands below it.
const BOTTOM: f32 = 52.0;

/// Helvetica's advance widths from the space to `~`, in thousandths of the size.
const ADVANCES: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];

#[derive(Clone, Copy)]
pub enum Font {
    Plain,
    /// Its digits are as wide as `Plain`'s, so amounts align in both.
    Bold,
    /// Every character is 0.6 of the size wide.
    Mono,
}

impl Font {
    const ALL: [(Name<'static>, Name<'static>); 3] = [
        (Name(b"F1"), Name(b"Helvetica")),
        (Name(b"F2"), Name(b"Helvetica-Bold")),
        (Name(b"F3"), Name(b"Courier")),
    ];
}

/// A font, its size and how light it prints: 0 is black.
#[derive(Clone, Copy)]
pub struct Style(pub Font, pub f32, pub f32);

pub struct Paper {
    pages: Vec<Content>,
    /// The baseline, from the page's bottom.
    y: f32,
}

impl Paper {
    pub fn new() -> Self {
        Self {
            pages: vec![Content::new()],
            y: TOP,
        }
    }

    /// Moves the baseline down.
    pub fn down(&mut self, by: f32) {
        self.y -= by;
    }

    /// Whether `height` had no room left on the page, which starts a new one.
    pub fn turned(&mut self, height: f32) -> bool {
        let full = self.y - height < BOTTOM;
        if full {
            self.pages.push(Content::new());
            self.y = TOP;
        }
        full
    }

    /// `text` from `x` on the baseline.
    pub fn text(&mut self, x: f32, style: Style, text: &str) {
        let y = self.y;
        write(self.page(), x, y, style, text);
    }

    /// `text` that ends at `x`: amounts, and headers in `Font::Plain`.
    pub fn right(&mut self, x: f32, style: Style, text: &str) {
        self.text(x - width(text, style.1), style, text);
    }

    /// `text` in lines that fill the page's width, each `leading` below the last.
    pub fn paragraph(&mut self, style: Style, leading: f32, text: &str) {
        for line in lines(LEFT, style, text) {
            self.turned(leading);
            self.down(leading);
            self.text(LEFT, style, &line);
        }
    }

    /// A line across the page, on the baseline.
    pub fn rule(&mut self) {
        let y = self.y;
        self.page()
            .set_stroke_gray(0.7)
            .set_line_width(0.5)
            .move_to(LEFT, y)
            .line_to(RIGHT, y)
            .stroke();
    }

    fn page(&mut self) -> &mut Content {
        self.pages.last_mut().expect("a paper has a page")
    }

    /// The PDF, with `footer` and the page's number under every page.
    pub fn finish(mut self, title: &str, author: &str, footer: &str, (year, month, day): (u16, u8, u8)) -> Vec<u8> {
        let count = self.pages.len();
        let style = Style(Font::Plain, 7.0, 0.4);
        for (n, page) in self.pages.iter_mut().enumerate() {
            write(page, LEFT, 32.0, style, footer);
            let number = format!("Seite {} von {count}", n + 1);
            write(page, RIGHT - width(&number, style.1), 32.0, style, &number);
        }

        let mut ids = (1..).map(Ref::new);
        let mut id = || ids.next().expect("a free id");
        let (catalog, tree, info) = (id(), id(), id());
        let fonts = Font::ALL.map(|(name, base)| (name, base, id()));
        let pages: Vec<(Ref, Ref)> = self.pages.iter().map(|_| (id(), id())).collect();

        let mut pdf = Pdf::new();
        pdf.catalog(catalog).pages(tree).lang(TextStr("de-AT"));
        pdf.document_info(info)
            .title(TextStr(title))
            .author(TextStr(author))
            .creation_date(Date::new(year).month(month).day(day));
        pdf.pages(tree)
            .kids(pages.iter().map(|(page, _)| *page))
            .count(i32::try_from(count).unwrap_or(i32::MAX));
        for (_, base, font) in fonts {
            pdf.type1_font(font)
                .base_font(base)
                .encoding_predefined(Name(b"WinAnsiEncoding"));
        }
        for ((page, content), text) in pages.into_iter().zip(self.pages) {
            let mut page = pdf.page(page);
            page.media_box(Rect::new(0.0, 0.0, WIDTH, HEIGHT))
                .parent(tree)
                .contents(content);
            let mut resources = page.resources();
            let mut named = resources.fonts();
            for (name, _, font) in fonts {
                named.pair(name, font);
            }
            named.finish();
            resources.finish();
            page.finish();
            pdf.stream(content, &text.finish());
        }
        pdf.finish()
    }
}

fn write(page: &mut Content, x: f32, y: f32, Style(font, size, gray): Style, text: &str) {
    page.begin_text()
        .set_fill_gray(gray)
        .set_font(Font::ALL[font as usize].0, size)
        .next_line(x, y)
        .show(Str(&ansi(text)))
        .end_text();
}

/// `text` in lines that fit between `x` and the right margin.
pub fn lines(x: f32, style: Style, text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("a line");
        if line.is_empty() {
            line.push_str(word);
        } else if width(&format!("{line} {word}"), style.1) > RIGHT - x {
            lines.push(word.into());
        } else {
            line.push(' ');
            line.push_str(word);
        }
    }
    lines
}

/// `text` in Helvetica of `size`. Every letter past ASCII counts as an `ö`.
fn width(text: &str, size: f32) -> f32 {
    let advance = |c: char| {
        (c as usize)
            .checked_sub(32)
            .and_then(|i| ADVANCES.get(i))
            .map_or(556.0, |w| f32::from(*w))
    };
    text.chars().map(advance).sum::<f32>() * size / 1000.0
}

/// `WinAnsiEncoding`: Latin-1 and a few signs; `?` for what it lacks.
fn ansi(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| match c {
            ' '..='~' | '\u{a0}'..='\u{ff}' => c as u8,
            '€' => 0x80,
            '„' => 0x84,
            '…' => 0x85,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '–' => 0x96,
            '—' => 0x97,
            _ => b'?',
        })
        .collect()
}
