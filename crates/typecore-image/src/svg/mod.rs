//! SVG pictures read into display list items.
//!
//! A picture whose bytes are an SVG document (an `asvg:svgBlip`, or a
//! metafile `typecore-emf` played to SVG) reaches a backend as
//! [`ImageFormat::Svg`](typecore_draw::ImageFormat::Svg). The SVG writer
//! embeds it as it is; the raster and PDF backends draw it through their own
//! path, paint, clip and filter code instead, so a PNG holds pixels from one
//! rasterizer only and a PDF draws a metafile's picture as vectors and an
//! `asvg:svgBlip` through the raster's 300 dpi print raster, as PowerPoint
//! does. This module turns
//! the document into those items once: `usvg` parses it (CSS, `<use>`,
//! units and inheritance resolved), and each node of its tree maps onto a
//! display list item.
//!
//! The document is untrusted. What reading it takes, each reference it makes
//! followed, is counted first and bounded (`bounds`). No file is read for an
//! `<image>` that names one (only `data:` URLs load), no system font is
//! read, and the embedded raster pictures are decoded within the amount of the page's pictures
//! ([`PictureWork`]), each once however often it is used. Text is set by `usvg` in the faces the caller hands over
//! ([`SvgFonts`]); a family none of them carries falls back to the first.
//!
//! What has no display list form is drawn without it and named in
//! [`SvgPicture::losses`]: a group's blend mode, a picture the decoder
//! refuses, text when no face was given.

mod bounds;
mod filter;
mod node;
mod paint;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use roxmltree::Document;
use typecore_draw::{DisplayList, ImageFormat, Item};
use usvg::{ImageHrefResolver, ImageKind, Options, Tree, fontdb};

use crate::corrections::file_format;
use crate::{ImageError, PictureWork};
use bounds::Budget;
pub(crate) use bounds::STEPS;

/// The faces an SVG picture's text is set in, loaded once and shared by
/// every picture a caller reads.
///
/// Holds one parsed face table per font file handed over; the file bytes
/// are shared with the caller, not copied. Released when the last clone is
/// dropped.
#[derive(Clone, Debug)]
pub struct SvgFonts {
    db: Arc<fontdb::Database>,
}

impl SvgFonts {
    /// The faces of `files`, each a font file's bytes; a collection
    /// contributes every face it holds. The first face loaded is the one a
    /// family no face carries falls back to.
    #[must_use]
    pub fn new(files: &[Arc<Vec<u8>>]) -> Self {
        let mut db = fontdb::Database::new();
        for file in files {
            db.load_font_source(fontdb::Source::Binary(file.clone()));
        }
        let first = db
            .faces()
            .next()
            .and_then(|face| face.families.first())
            .map(|(name, _)| name.clone());
        if let Some(name) = first {
            db.set_serif_family(name.clone());
            db.set_sans_serif_family(name.clone());
            db.set_monospace_family(name.clone());
            db.set_cursive_family(name.clone());
            db.set_fantasy_family(name);
        }
        Self { db: Arc::new(db) }
    }

    /// True when no face was loaded, so no text can be set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.db.is_empty()
    }

    /// How many values share this face table: this one and its clones,
    /// and whatever still holds one. The table is released when the count
    /// reaches zero; a picture read with it holds none of it.
    #[must_use]
    pub fn holders(&self) -> usize {
        Arc::strong_count(&self.db)
    }
}

/// Something an SVG picture holds that its display list does not draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SvgLoss {
    /// An embedded raster picture the decoder refused.
    UnreadPicture,
    /// Text, when no face was given to set it in.
    Text,
}

impl fmt::Display for SvgLoss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnreadPicture => f.write_str("a picture inside the SVG could not be decoded"),
            Self::Text => f.write_str("text inside the SVG is not drawn: no face was given"),
        }
    }
}

/// An SVG picture as a display list.
#[derive(Clone, Debug)]
pub struct SvgPicture {
    /// The drawing, in a list the size the caller asked for, its own
    /// image table holding the raster pictures the document embeds.
    pub list: DisplayList,
    /// What the document holds that the list does not draw, each kind once,
    /// in order.
    pub losses: Vec<SvgLoss>,
    /// The steps reading the document took, which drawing its list again takes as well.
    pub(crate) steps: u64,
}

/// The SVG document `bytes` as a display list `width` by `height` px: the
/// document's own size stretched to that box, as a picture's `<image>`
/// with `preserveAspectRatio="none"` draws it.
///
/// # Errors
///
/// [`ImageError::Malformed`] when `usvg` cannot read the document or
/// reading it would go past its bounds, [`ImageError::Draw`] when the box
/// is not a size above zero or a mapped item breaks a display list rule.
pub fn read_svg(
    bytes: &[u8],
    width: f64,
    height: f64,
    fonts: &SvgFonts,
) -> Result<SvgPicture, ImageError> {
    read_svg_within(bytes, width, height, fonts, &mut PictureWork::default())
}

/// [`read_svg`] of one of the pictures of a page: what reading it takes, whether it is read or
/// refused, is taken from `work`.
///
/// # Errors
///
/// As [`read_svg`], and [`ImageError::Malformed`] when the page has not the steps left.
pub fn read_svg_within(
    bytes: &[u8],
    width: f64,
    height: f64,
    fonts: &SvgFonts,
    work: &mut PictureWork,
) -> Result<SvgPicture, ImageError> {
    // Both outlive the options, whose reader of a `data:` URL borrows them.
    let budget = Budget::new(work.steps());
    let known = ImageHrefResolver::default_data_resolver();
    let mut options = Options {
        fontdb: fonts.db.clone(),
        ..Options::default()
    };
    // A picture names files on a machine it was never made on: only the
    // bytes a `data:` URL carries are read.
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options.image_href_resolver.resolve_data = Box::new(|mime, data, options| {
        embedded(mime, &data, &budget, || known(mime, data.clone(), options))
    });
    let text = std::str::from_utf8(bytes)
        .map_err(|_| ImageError::Malformed("SVG: the document is not UTF-8".into()))?;
    let malformed = |e: String| ImageError::Malformed(format!("SVG: {e}"));
    let read = budget.read(text, |doc| drawn(doc, &options, width, height, fonts, work));
    let steps = budget.taken();
    work.step(steps);
    let mut picture = read.map_err(malformed)??;
    picture.steps = steps;
    Ok(picture)
}

/// What `then` makes of the SVG document `text` parsed as XML, held to the bounds [`read_svg`]
/// draws it within.
///
/// # Errors
///
/// [`ImageError::Malformed`] when `text` is not XML or reading it would go past its bounds.
pub fn with_document<R>(
    text: &str,
    then: impl FnOnce(&Document<'_>) -> R,
) -> Result<R, ImageError> {
    Budget::new(STEPS)
        .read(text, then)
        .map_err(|e| ImageError::Malformed(format!("SVG: {e}")))
}

/// What `known`, the reader of `usvg`, makes of the picture `data` that a `data:` URL carries as
/// `mime`. A document is read when `budget` has the steps for it left. Bytes that are no text are
/// a raster picture, by their type or their signature, or nothing: `usvg` would unpack a
/// compressed document and read it past the budget.
fn embedded(
    mime: &str,
    data: &[u8],
    budget: &Budget,
    known: impl FnOnce() -> Option<ImageKind>,
) -> Option<ImageKind> {
    let typed = matches!(
        mime,
        "image/jpg" | "image/jpeg" | "image/png" | "image/gif" | "image/webp"
    );
    match std::str::from_utf8(data) {
        _ if typed => known(),
        Ok(text) => budget.read(text, |_| known()).ok().flatten(),
        Err(_) => match file_format(data) {
            Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::Webp) => {
                known()
            }
            _ => None,
        },
    }
}

/// The document `doc`, within its bounds, as a display list.
fn drawn(
    doc: &Document<'_>,
    options: &Options<'_>,
    width: f64,
    height: f64,
    fonts: &SvgFonts,
    work: &mut PictureWork,
) -> Result<SvgPicture, ImageError> {
    let mut list = DisplayList::new(width, height)?;
    let tree =
        Tree::from_xmltree(doc, options).map_err(|e| ImageError::Malformed(format!("SVG: {e}")))?;
    let size = tree.size();
    let scale = typecore_draw::Affine::scale(
        width / f64::from(size.width()),
        height / f64::from(size.height()),
    );
    let mut reader = node::Reader::new(
        &mut list,
        node::FixedStrokes::new(fixed_strokes(doc), scale),
        work,
    );
    if fonts.is_empty() && holds_text(doc) {
        reader.lose(SvgLoss::Text);
    }
    let mut root = reader.group(tree.root())?;
    root.transform = scale.then(root.transform);
    let losses = reader.into_losses();
    list.items = if root.items.is_empty() {
        Vec::new()
    } else {
        vec![Item::Group(root)]
    };
    list.validate()?;
    Ok(SvgPicture {
        list,
        losses,
        steps: 0,
    })
}

/// The ids of the elements whose stroke does not scale with the document
/// (`vector-effect="non-scaling-stroke"`): their stroke width is a width on
/// the list, whatever the transforms and the picture's box. `usvg` reads the
/// property and does not keep it, so it is read here, for the elements that
/// carry an id; a metafile's strokes always do (`typecore-emf`).
fn fixed_strokes(doc: &Document<'_>) -> BTreeSet<String> {
    doc.descendants()
        .filter(|n| n.attribute("vector-effect") == Some("non-scaling-stroke"))
        .filter_map(|n| n.attribute("id"))
        .map(String::from)
        .collect()
}

/// True when the document has a `<text>` element with characters in it.
fn holds_text(doc: &Document<'_>) -> bool {
    doc.descendants()
        .filter(|n| n.tag_name().name() == "text")
        .any(|n| {
            n.descendants()
                .any(|d| d.text().is_some_and(|t| !t.trim().is_empty()))
        })
}

#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
pub(crate) mod tests;
