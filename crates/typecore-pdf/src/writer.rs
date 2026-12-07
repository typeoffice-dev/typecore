//! The document: object numbering, the page tree, the info dictionary and
//! the streams every page writes through.

use std::collections::{BTreeMap, BTreeSet};

use pdf_writer::types::PageMode;
use pdf_writer::{Date, Filter, Finish, Pdf, Ref, TextStr};
use typecore_raster::{MAX_PIXELS, PrintKey};

use crate::fonts::Fonts;
use crate::handout::write_sheet;
use crate::outline::{Bookmark, write_outline};
use crate::page::{PendingPage, finish_form, finish_page, walk_page};
use crate::unshown::UnshownMark;
use crate::{PdfDate, PdfError, PdfOptions, PdfOutput, PdfPage};

/// The Flate level every stream is deflated at.
const FLATE_LEVEL: u8 = 6;

/// The `/Producer` string.
const PRODUCER: &str = concat!("typecore-pdf ", env!("CARGO_PKG_VERSION"));

/// The file under construction, the next free object number, and the
/// image objects written so far.
pub(crate) struct Writer {
    pub(crate) pdf: Pdf,
    next_ref: i32,
    /// Every picture's image object with its size in pixels, keyed by
    /// where the picture's bytes live, so a logo on every slide is one
    /// object. The pages borrowed for the export hold the bytes, so no
    /// address comes back as another picture's while this lives.
    pub(crate) images: BTreeMap<(usize, usize), (Ref, u32, u32)>,
    /// The pictures, by the same key, that did not decode: each is tried once and drawn as a
    /// box wherever it stands.
    pub(crate) unread: BTreeSet<(usize, usize)>,
    /// How a picture that cannot be shown is marked ([`PdfOptions::unshown`]).
    pub(crate) unshown: Option<UnshownMark>,
    /// The image object of every filtered SVG picture's print raster, by
    /// its cache key, so a picture laid the same way on many pages is one
    /// object.
    pub(crate) prints: BTreeMap<PrintKey, Ref>,
    /// The pixels of the print rasters drawn so far, held to
    /// `print_budget`.
    pub(crate) print_pixels: u64,
    /// The most print raster pixels this export draws ([`PRINT_BUDGET`]).
    pub(crate) print_budget: u64,
}

/// The most print raster pixels one export draws: [`MAX_PIXELS`], eight
/// full-slide rasters at 300 dpi. A filtered SVG picture past it is written
/// as vectors, its filtered groups as rasters at the page's own raster
/// scale, as every other filtered group is.
pub(crate) const PRINT_BUDGET: u64 = MAX_PIXELS;

impl Writer {
    pub(crate) fn new() -> Self {
        Self {
            pdf: Pdf::new(),
            next_ref: 1,
            images: BTreeMap::new(),
            unread: BTreeSet::new(),
            unshown: None,
            prints: BTreeMap::new(),
            print_pixels: 0,
            print_budget: PRINT_BUDGET,
        }
    }

    /// The next object number, in the order objects are asked for.
    pub(crate) fn alloc(&mut self) -> Ref {
        let id = Ref::new(self.next_ref);
        self.next_ref += 1;
        id
    }

    /// Write `data` as a Flate stream and return its object.
    pub(crate) fn flate_stream(&mut self, data: &[u8]) -> Ref {
        let id = self.alloc();
        self.flate_stream_at(id, data);
        id
    }

    /// Write `data` as a Flate stream under an object number already
    /// taken, for a stream another object was written pointing at.
    pub(crate) fn flate_stream_at(&mut self, id: Ref, data: &[u8]) {
        let deflated = deflate(data);
        self.pdf.stream(id, &deflated).filter(Filter::FlateDecode);
    }
}

/// zlib-wrapped Flate, as `FlateDecode` reads it.
pub(crate) fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, FLATE_LEVEL)
}

fn pdf_date(date: PdfDate) -> Date {
    Date::new(date.year)
        .month(date.month)
        .day(date.day)
        .hour(date.hour)
        .minute(date.minute)
        .second(date.second)
        .utc_offset_hour(0)
        .utc_offset_minute(0)
}

/// Write every page and close the document.
pub(crate) fn export_document(
    pages: &[PdfPage<'_>],
    options: &PdfOptions,
) -> Result<PdfOutput, PdfError> {
    export_within(pages, options, PRINT_BUDGET)
}

/// [`export_document`], drawing at most `print_budget` print raster pixels.
pub(crate) fn export_within(
    pages: &[PdfPage<'_>],
    options: &PdfOptions,
    print_budget: u64,
) -> Result<PdfOutput, PdfError> {
    let mut writer = Writer::new();
    writer.print_budget = print_budget;
    writer.unshown = options.unshown.clone();
    let catalog_id = writer.alloc();
    let page_tree_id = writer.alloc();
    let info_id = writer.alloc();

    // Every page is walked first, because the faces a document embeds
    // are the faces every page drew with, cut down to the glyphs every
    // page showed; a page's content stream is closed afterwards, once
    // the fonts its text names exist.
    let mut fonts = Fonts::new();
    let mut pending = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        pending.push(walk_page(&mut writer, index + 1, page, &mut fonts)?);
    }
    let embedded = fonts.embed(&mut writer);

    let mut undrawn = Vec::new();
    // The named places each given page holds, which an internal link to one
    // goes to: the destination of that page.
    let anchors: Vec<&[&str]> = pages.iter().map(|page| page.anchors).collect();
    // `destinations` answers, for each page the caller gave, the page
    // object a bookmark for it points at. A handout sheet is the
    // destination of every slide it carries.
    let (page_ids, destinations) = if let Some(handout) = options.handout {
        write_handout(
            &mut writer,
            handout,
            pages,
            pending,
            page_tree_id,
            &embedded,
            &mut undrawn,
        )
    } else {
        // A link to a slide names the page object that slide becomes, so
        // every page's number is taken before any page is written.
        let ids: Vec<Ref> = pending.iter().map(|_| writer.alloc()).collect();
        for (index, page) in pending.into_iter().enumerate() {
            finish_page(
                &mut writer,
                index + 1,
                page,
                ids[index],
                page_tree_id,
                &embedded,
                &ids,
                &anchors,
                &mut undrawn,
            );
        }
        let destinations = ids.clone();
        (ids, destinations)
    };
    // The bookmarks are built in the order the caller gave the pages,
    // whatever order the file writes them in, because a notes page nests
    // under the page before it and a handout writes the notes last.
    let marks: Vec<Bookmark<'_>> = pages
        .iter()
        .zip(&destinations)
        .map(|(page, dest)| bookmark(page, *dest))
        .collect();
    let outline_id = write_outline(&mut writer, &marks);

    let count = i32::try_from(page_ids.len()).unwrap_or(i32::MAX);
    writer
        .pdf
        .pages(page_tree_id)
        .kids(page_ids.iter().copied())
        .count(count);
    let mut catalog = writer.pdf.catalog(catalog_id);
    catalog.pages(page_tree_id);
    if let Some(outline_id) = outline_id {
        // Without the mode most readers open with the panel shut, and a
        // bookmark nobody sees is a bookmark nobody has.
        catalog
            .outlines(outline_id)
            .page_mode(PageMode::UseOutlines);
    }
    catalog.finish();

    let date = pdf_date(options.creation_date);
    let mut info = writer.pdf.document_info(info_id);
    info.producer(TextStr(PRODUCER))
        .creation_date(date)
        .modified_date(date);
    if let Some(title) = &options.title {
        info.title(TextStr(title));
    }
    info.finish();

    Ok(PdfOutput {
        pdf: writer.pdf.finish(),
        undrawn,
    })
}

/// What a page contributes to the outline, pointing at the page object
/// that carries it.
fn bookmark<'a>(page: &PdfPage<'a>, dest: Ref) -> Bookmark<'a> {
    Bookmark {
        title: page.title,
        section: page.section,
        notes: page.notes,
        dest,
    }
}

/// Lay the slides out on sheets: each slide as a form, the sheets that
/// place them, and then the notes pages at their own size.
///
/// A notes page takes no slot on a sheet, because a handout is the
/// slides. It follows the sheets on a page of its own, so nothing the
/// caller handed over is dropped and the bookmarks still nest it under
/// its slide.
fn write_handout(
    writer: &mut Writer,
    handout: crate::Handout,
    pages: &[PdfPage<'_>],
    pending: Vec<PendingPage>,
    parent: Ref,
    embedded: &crate::fonts::Embedded,
    undrawn: &mut Vec<crate::Undrawn>,
) -> (Vec<Ref>, Vec<Ref>) {
    let anchors: Vec<&[&str]> = pages.iter().map(|page| page.anchors).collect();
    // Every slide becomes a form before any sheet names one, so a sheet
    // that carries six slides is written once with six names in it.
    let mut forms = Vec::new();
    let mut notes = Vec::new();
    for (index, page) in pending.into_iter().enumerate() {
        if pages[index].notes {
            notes.push((index, page));
            continue;
        }
        let size = page.size_pt();
        let form = finish_form(writer, index + 1, page, embedded, undrawn);
        forms.push((index, form, size));
    }

    let mut ids = Vec::new();
    let mut destinations = vec![Ref::new(1); pages.len()];
    for slot in forms.chunks(handout.per_page.count()) {
        let placed: Vec<(Ref, (f32, f32))> =
            slot.iter().map(|(_, form, size)| (*form, *size)).collect();
        let sheet_id = write_sheet(writer, handout, &placed, parent);
        for (index, _, _) in slot {
            destinations[*index] = sheet_id;
        }
        ids.push(sheet_id);
    }

    for (index, page) in notes {
        let page_id = writer.alloc();
        // A notes page after the sheets links to the sheet a slide is on.
        finish_page(
            writer,
            index + 1,
            page,
            page_id,
            parent,
            embedded,
            &destinations,
            &anchors,
            undrawn,
        );
        destinations[index] = page_id;
        ids.push(page_id);
    }
    (ids, destinations)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_draw::{DisplayList, ImageData, ImageFormat, Item, Picture, Rect, SvgOrigin};

    use super::*;

    /// A list holding `n` filtered SVG pictures of their own, each over the
    /// whole 32 by 32 px page.
    fn pictures(n: usize) -> DisplayList {
        let mut list = DisplayList::new(32.0, 32.0).expect("a list");
        for i in 0..n {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" id="p{i}"><filter id="f"><feGaussianBlur stdDeviation="1"/></filter><rect x="2" y="2" width="6" height="6" fill="#00ff00" filter="url(#f)"/></svg>"##
            );
            let id = list
                .add_image(ImageData {
                    format: ImageFormat::Svg(SvgOrigin::Blip),
                    bytes: Arc::from(svg.as_bytes()),
                    width: 10,
                    height: 10,
                })
                .expect("an image");
            list.items.push(Item::Picture(
                Picture::new(id, Rect::new(0.0, 0.0, 32.0, 32.0), None).expect("a picture"),
            ));
        }
        list
    }

    #[test]
    fn print_rasters_past_the_budget_are_written_as_vectors() {
        // Each picture's raster is 100 by 100 pixels; the budget takes two.
        let list = pictures(3);
        let out = export_within(&[PdfPage::new(&list, &[])], &PdfOptions::default(), 25_000)
            .expect("exported");
        let rasters = out.pdf.windows(10).filter(|w| w == b"/Width 100").count();
        assert_eq!(rasters, 4, "two rasters and their masks");
        assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    }
}
