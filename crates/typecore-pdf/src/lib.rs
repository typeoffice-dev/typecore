//! The PDF backend: a display list written as vector PDF with selectable text.
//!
//! One slide becomes one page at the slide's size, or, when the caller
//! asks for a handout, several slides share a sheet of paper. The input is
//! a slide's display list (`typecore-draw`) and the faces its glyph runs
//! are drawn from, the same input the raster and SVG backends read, so the
//! page draws what the PNG and the SVG draw. Slide pixels become points at
//! 72/96, so a 960 x 540 px slide is a 720 x 405 pt page.
//!
//! What a page carries:
//!
//! - paths with solid fills and strokes (fill rule, dash, cap, join,
//!   miter limit, per-paint opacity);
//! - linear and radial gradients as axial and radial shadings painted into
//!   the path's clip, a translucent stop through a luminosity soft mask, and
//!   `repeat` and `reflect` spreads as the stop function stitched across the
//!   painted area;
//! - patterns as coloured tiling patterns whose cell is the pattern's
//!   items drawn by the same walk as the page;
//! - a gradient or pattern stroke as the stroke's outline
//!   (`typecore-draw`'s stroker) filled with that paint;
//! - group opacity as an isolated transparency group, and a mask as a
//!   luminosity or alpha soft mask over such a group;
//! - clip paths;
//! - JPEG pictures with their bytes kept (`DCTDecode`); every other
//!   picture decoded by `typecore-image` and written as `FlateDecode`
//!   samples with an `SMask` for alpha; an SVG picture read into display
//!   list items by `typecore-image` and drawn in place as vectors;
//! - a filtered group drawn by `typecore-raster` at [`RASTER_SCALE`]
//!   times the slide's pixel size and placed as an image with an alpha
//!   mask, the one place a page holds pixels, and the same pixels a PNG of
//!   the slide holds;
//! - a link (a group's or a glyph run's) as a link annotation over what it
//!   draws: a URL as a URI action, a slide jump as a go-to to that page,
//!   and no annotation for the end of the show, for which PDF has no
//!   portable action ([`links`] states why);
//! - glyph runs as the outlines of their glyphs, the outlines every backend
//!   draws, and over each run one invisible text object through the face
//!   the outlines were drawn from, embedded once per document and subset to
//!   the glyphs the document showed. The text is shown in rendering mode 3,
//!   so it paints nothing; what it adds is that the page reads, searches
//!   and copies as text.
//!
//! What it does not draw, each counted in [`PdfOutput::undrawn`] so a caller
//! can tell a page that lost something from one that did not: text whose
//! face `subsetter` refused (its outlines are drawn, its text layer is
//! not), and what an SVG picture held that its display list cannot carry.
//!
//! What the document carries beside its pages: bookmarks, when a page names
//! a [`title`](PdfPage::title) or a [`section`](PdfPage::section), and
//! handout sheets, when [`PdfOptions::handout`] names a layout ([`outline`]
//! and [`handout`] state how).
//!
//! Determinism: the bytes are a function of the pages and of [`PdfOptions`]
//! alone. `/CreationDate` and `/ModDate` are the caller's fixed
//! [`PdfDate`], the trailer carries no `/ID`, streams are deflated with the
//! pure-Rust `miniz_oxide`, rasters come from `typecore-raster`, and
//! every object number and resource name is assigned in document order.
//!
//! Memory: the document is built in memory and returned whole; besides it,
//! one decoded picture (at most `typecore_image::MAX_PIXELS` pixels) and
//! one filtered group's raster (at most `typecore_raster::MAX_PIXELS`)
//! are held at a time, and the font subsets are built once at the end.

mod draw;
mod error;
mod fonts;
mod handout;
mod images;
mod jpeg;
mod links;
mod outline;
mod page;
mod paths;
mod raster;
mod shading;
mod text;
mod tiling;
mod unshown;
mod writer;

pub use error::PdfError;
pub use raster::RASTER_SCALE;
pub use unshown::UnshownMark;

use std::sync::Arc;

use typecore_draw::DisplayList;
use typecore_font::FontFace;

/// A calendar date and time of day, read as UTC.
///
/// The document's `/CreationDate` and `/ModDate`. It is a value the caller
/// chooses, never the clock, which is what keeps two exports of one deck
/// byte-equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfDate {
    /// The year, 0 to 9999.
    pub year: u16,
    /// The month, 1 to 12.
    pub month: u8,
    /// The day of the month, 1 to 31.
    pub day: u8,
    /// The hour, 0 to 23.
    pub hour: u8,
    /// The minute, 0 to 59.
    pub minute: u8,
    /// The second, 0 to 59.
    pub second: u8,
}

impl PdfDate {
    /// The date an export carries when the caller names none:
    /// 2000-01-01 00:00:00 UTC.
    pub const FIXED: Self = Self {
        year: 2000,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
}

impl Default for PdfDate {
    fn default() -> Self {
        Self::FIXED
    }
}

/// The paper a handout's sheets are cut to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
    /// 210 x 297 mm.
    #[default]
    A4,
    /// 8.5 x 11 in.
    Letter,
}

impl Paper {
    /// The sheet in points, portrait: width then height.
    #[must_use]
    pub fn portrait_pt(self) -> (f32, f32) {
        match self {
            // 210 mm and 297 mm at 72 points to the inch.
            Self::A4 => (595.2756, 841.8898),
            Self::Letter => (612.0, 792.0),
        }
    }
}

/// How many slides one handout sheet carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandoutSlots {
    /// Two down a portrait sheet.
    #[default]
    Two,
    /// Three down the left of a portrait sheet, ruled lines beside each.
    Three,
    /// Four on a landscape sheet, two by two.
    Four,
    /// Six on a portrait sheet, two by three.
    Six,
    /// Nine on a portrait sheet, three by three.
    Nine,
}

/// Lay the slides out on paper rather than one page per slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Handout {
    /// How many slides a sheet carries.
    pub per_page: HandoutSlots,
    /// The paper the sheets are cut to.
    pub paper: Paper,
}

/// Export options.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PdfOptions {
    /// The document's creation and modification date. Defaults to
    /// [`PdfDate::FIXED`].
    pub creation_date: PdfDate,
    /// The document's `/Title`, written when set.
    pub title: Option<String>,
    /// Lay the slides out on paper sheets instead of giving each its own
    /// page. A page marked [`PdfPage::notes`] takes no slot: the notes
    /// follow the sheets at their own size, each on a page of its own.
    pub handout: Option<Handout>,
    /// The icon and the words a picture that cannot be shown is marked with inside its box;
    /// without them the box has its border alone.
    pub unshown: Option<UnshownMark>,
}

/// One page to export: a slide's display list and the faces its glyph
/// runs are drawn from.
#[derive(Debug, Clone, Copy)]
pub struct PdfPage<'a> {
    /// What the slide draws. Its size gives the page its size.
    pub list: &'a DisplayList,
    /// The faces the list's glyph runs are drawn from, `faces[i]` for the
    /// list's face `i` (the renderer's `Rendered::faces`). An SVG picture's
    /// text is set in them too.
    pub faces: &'a [Arc<FontFace>],
    /// The name this page takes in the document's bookmarks. Nothing
    /// here reads a title out of the slide: an outline entry naming the
    /// wrong run would be the same defect as extracting the wrong text.
    pub title: Option<&'a str>,
    /// The section this page belongs to, by the name a reader should
    /// see. Consecutive pages naming one section become one bookmark
    /// with those pages under it; a page naming none sits at the top
    /// level. The name is resolved by the caller, so this crate reads no
    /// presentation model.
    pub section: Option<&'a str>,
    /// Whether this page carries a slide's speaker notes rather than the
    /// slide. A notes page nests under the page before it in the
    /// bookmarks and takes no handout slot.
    pub notes: bool,
    /// The named places (bookmarks) this page holds, which a link moving to
    /// one of them goes to.
    pub anchors: &'a [&'a str],
}

impl<'a> PdfPage<'a> {
    /// The page of `list` drawn from `faces` alone: no name in the
    /// bookmarks, and a slide rather than a page of notes. A caller
    /// adding either writes them over this
    /// (`PdfPage { title: Some(name), ..PdfPage::new(list, faces) }`).
    #[must_use]
    pub fn new(list: &'a DisplayList, faces: &'a [Arc<FontFace>]) -> Self {
        Self {
            list,
            faces,
            title: None,
            section: None,
            notes: false,
            anchors: &[],
        }
    }
}

/// A kind of content the exporter does not draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UndrawnKind {
    /// Text the page carries no text object for: a run whose face could
    /// not be embedded. Its outlines are drawn either way.
    Text,
    /// Something an SVG picture holds that its display list cannot carry
    /// (`typecore_image::SvgLoss`).
    SvgPicture,
    /// A picture whose file does not decode, written as a box with a border.
    Picture,
}

/// How many times one kind of content was left out of one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undrawn {
    /// The page, 1-based, in the order the pages were given. It counts
    /// the slide the caller handed over, not the sheet a handout laid it
    /// on, so what a page lost reads the same either way.
    pub page: usize,
    /// What was left out.
    pub kind: UndrawnKind,
    /// How many elements of that kind the page held.
    pub count: usize,
}

/// A finished export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfOutput {
    /// The PDF file's bytes.
    pub pdf: Vec<u8>,
    /// What was left out of which page, in page order and then in
    /// [`UndrawnKind`] order. Empty when every page was drawn whole.
    pub undrawn: Vec<Undrawn>,
}

/// Export the pages, in order, as one PDF document.
///
/// # Errors
///
/// [`PdfError::NoPages`] when `pages` is empty, and for a page:
/// [`PdfError::Invalid`] when its list breaks one of its own rules,
/// [`PdfError::NoFace`] for a glyph run whose face was not given,
/// [`PdfError::Image`] for a picture no decoder reads,
/// [`PdfError::Raster`] when a filtered group cannot be drawn, and
/// [`PdfError::UnsafeLink`] for a link that would run code.
pub fn export(pages: &[PdfPage<'_>], options: &PdfOptions) -> Result<PdfOutput, PdfError> {
    if pages.is_empty() {
        return Err(PdfError::NoPages);
    }
    writer::export_document(pages, options)
}
