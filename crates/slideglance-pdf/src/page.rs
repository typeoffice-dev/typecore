//! One page: a display list walked into a content stream, the resources
//! the stream names, and the page or form object it closes into. The same
//! canvas holds the content of a transparency group, a soft mask and a
//! pattern cell.

use std::collections::BTreeMap;

use pdf_writer::types::{BlendMode, MaskType};
use pdf_writer::writers::Resources;
use pdf_writer::{Content, Dict, Filter, Finish, Name, Rect, Ref};
use slideglance_draw::Affine;

use crate::draw::{Walk, render_items};
use crate::fonts::{Embedded, Fonts};
use crate::links::{PlacedLink, write_links};
use crate::text::{PlannedRun, write_runs};
use crate::writer::{Writer, deflate};
use crate::{PdfError, PdfPage, Undrawn, UndrawnKind};

/// Points per CSS pixel: a slide is laid out at 96 dpi and a PDF page is
/// measured in 1/72 in.
pub(crate) const PT_PER_PX: f64 = 72.0 / 96.0;

/// A soft mask a graphics state applies: the form holding it and whether
/// its luminosity or its alpha is the mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SoftMask {
    pub(crate) form: Ref,
    pub(crate) luminosity: bool,
}

/// A key of one external graphics state: the two alphas in thousandths,
/// the blend mode and the soft mask, so equal states share one dictionary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct GsKey {
    fill_alpha: u16,
    stroke_alpha: u16,
    blend: u8,
    mask: Option<(i32, bool)>,
}

fn thousandths(alpha: f32) -> u16 {
    // Clamped to 0..=1000 before the cast, so it is exact.
    (alpha.clamp(0.0, 1.0) * 1000.0).round() as u16
}

/// The colour space a transparency group declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupColor {
    /// None declared: a group composited into its parent.
    Parent,
    /// `DeviceRGB`: a luminosity mask drawn in colour.
    Rgb,
    /// `DeviceGray`: a luminosity mask drawn as a gray shading.
    Gray,
}

/// A content stream and the resources it names: a page, a transparency
/// group, a soft mask or a pattern cell.
pub(crate) struct Canvas {
    pub(crate) content: Content,
    /// The matrix from the walk's coordinates to the canvas's default
    /// coordinate space, which a tiling pattern's `/Matrix` is relative to:
    /// the page's pixel-to-point flip on a page and in the forms drawn on
    /// it, the identity inside a pattern cell.
    pub(crate) base: Affine,
    x_objects: Vec<(String, Ref)>,
    ext_g_states: Vec<(String, Ref)>,
    gs_index: BTreeMap<GsKey, String>,
    patterns: Vec<(String, Ref)>,
    shadings: Vec<(String, Ref)>,
    fonts: Vec<(String, Ref)>,
    font_index: BTreeMap<i32, String>,
}

impl Canvas {
    pub(crate) fn new(base: Affine) -> Self {
        Self {
            content: Content::new(),
            base,
            x_objects: Vec::new(),
            ext_g_states: Vec::new(),
            gs_index: BTreeMap::new(),
            patterns: Vec::new(),
            shadings: Vec::new(),
            fonts: Vec::new(),
            font_index: BTreeMap::new(),
        }
    }

    /// Name a font for this canvas, in first-use order. One font is
    /// named once however many runs of the page read it.
    pub(crate) fn font(&mut self, id: Ref) -> String {
        if let Some(name) = self.font_index.get(&id.get()) {
            return name.clone();
        }
        let name = format!("F{}", self.fonts.len() + 1);
        self.fonts.push((name.clone(), id));
        self.font_index.insert(id.get(), name.clone());
        name
    }

    /// Name an XObject for this canvas, in first-use order.
    pub(crate) fn x_object(&mut self, id: Ref) -> String {
        let name = format!("Im{}", self.x_objects.len() + 1);
        self.x_objects.push((name.clone(), id));
        name
    }

    /// Name a tiling pattern for this canvas.
    pub(crate) fn pattern(&mut self, id: Ref) -> String {
        let name = format!("P{}", self.patterns.len() + 1);
        self.patterns.push((name.clone(), id));
        name
    }

    /// Name a shading for this canvas.
    pub(crate) fn shading(&mut self, id: Ref) -> String {
        let name = format!("Sh{}", self.shadings.len() + 1);
        self.shadings.push((name.clone(), id));
        name
    }

    /// Name the graphics state with these alphas, blend mode and soft mask,
    /// writing it the first time it is asked for.
    pub(crate) fn ext_g_state(
        &mut self,
        writer: &mut Writer,
        fill_alpha: f32,
        stroke_alpha: f32,
        blend: BlendMode,
        mask: Option<SoftMask>,
    ) -> String {
        let key = GsKey {
            fill_alpha: thousandths(fill_alpha),
            stroke_alpha: thousandths(stroke_alpha),
            blend: blend as u8,
            mask: mask.map(|m| (m.form.get(), m.luminosity)),
        };
        if let Some(name) = self.gs_index.get(&key) {
            return name.clone();
        }
        let id = writer.alloc();
        let mut state = writer.pdf.ext_graphics(id);
        state
            .non_stroking_alpha(fill_alpha)
            .stroking_alpha(stroke_alpha)
            .blend_mode(blend);
        if let Some(mask) = mask {
            let mut soft = state.soft_mask();
            soft.group(mask.form);
            if mask.luminosity {
                soft.subtype(MaskType::Luminosity);
            } else {
                soft.subtype(MaskType::Alpha);
            }
            soft.finish();
        }
        state.finish();
        let name = format!("GS{}", self.ext_g_states.len() + 1);
        self.ext_g_states.push((name.clone(), id));
        self.gs_index.insert(key, name.clone());
        name
    }

    /// Take the content written so far, leaving the canvas empty.
    pub(crate) fn take_content(&mut self) -> Vec<u8> {
        std::mem::replace(&mut self.content, Content::new())
            .finish()
            .into_vec()
    }

    pub(crate) fn write_resources(&self, mut resources: Resources<'_>) {
        fn write(dict: Dict<'_>, entries: &[(String, Ref)]) {
            let mut dict = dict;
            for (name, id) in entries {
                dict.pair(Name(name.as_bytes()), *id);
            }
            dict.finish();
        }
        if !self.x_objects.is_empty() {
            write(resources.x_objects(), &self.x_objects);
        }
        if !self.ext_g_states.is_empty() {
            write(resources.ext_g_states(), &self.ext_g_states);
        }
        if !self.patterns.is_empty() {
            write(resources.patterns(), &self.patterns);
        }
        if !self.shadings.is_empty() {
            write(resources.shadings(), &self.shadings);
        }
        if !self.fonts.is_empty() {
            write(resources.fonts(), &self.fonts);
        }
        resources.finish();
    }
}

/// Write a canvas as a transparency group form XObject with `bbox`.
pub(crate) fn write_form(
    writer: &mut Writer,
    mut canvas: Canvas,
    bbox: Rect,
    color: GroupColor,
) -> Ref {
    let deflated = deflate(&canvas.take_content());
    let id = writer.alloc();
    let mut form = writer.pdf.form_xobject(id, &deflated);
    form.filter(Filter::FlateDecode);
    form.bbox(bbox);
    let mut group = form.group();
    group.transparency().isolated(true);
    match color {
        GroupColor::Parent => {}
        GroupColor::Rgb => group.color_space().device_rgb(),
        GroupColor::Gray => group.color_space().device_gray(),
    }
    group.finish();
    canvas.write_resources(form.resources());
    form.finish();
    id
}

/// A display list rectangle as a PDF rectangle (left, top, right, bottom
/// in the walk's coordinates).
pub(crate) fn pdf_rect(rect: slideglance_draw::Rect) -> Rect {
    Rect::new(
        rect.x as f32,
        rect.y as f32,
        rect.right() as f32,
        rect.bottom() as f32,
    )
}

/// A display list map as a PDF `cm` operand: `[a b c d e f]` with
/// `x' = a x + c y + e` and `y' = b x + d y + f`.
pub(crate) fn pdf_matrix(at: Affine) -> [f32; 6] {
    at.matrix().map(|v| v as f32)
}

/// `q cm` for an item drawn with `at`, when it is not the identity.
pub(crate) fn push_transform(content: &mut Content, at: Affine) {
    content.save_state();
    if at != Affine::IDENTITY {
        content.transform(pdf_matrix(at));
    }
}

/// One page walked but not yet written: a document embeds its faces
/// only once every page has named the glyphs it draws, and a page's
/// content stream cannot be closed before the fonts its text names
/// exist.
pub(crate) struct PendingPage {
    canvas: Canvas,
    width_pt: f32,
    height_pt: f32,
    undrawn: BTreeMap<UndrawnKind, usize>,
    runs: Vec<PlannedRun>,
    links: Vec<PlacedLink>,
}

/// Draw one slide's display list into a canvas and plan the text layer
/// and the links over it.
pub(crate) fn walk_page(
    writer: &mut Writer,
    page_no: usize,
    page: &PdfPage<'_>,
    fonts: &mut Fonts,
) -> Result<PendingPage, PdfError> {
    page.list.validate().map_err(|error| PdfError::Invalid {
        page: page_no,
        error,
    })?;
    let bounds = page.list.bounds();
    let width_pt = (bounds.width * PT_PER_PX) as f32;
    let height_pt = (bounds.height * PT_PER_PX) as f32;
    // The page's user space is the slide's pixel space: points per pixel
    // on both axes, y flipped so the slide's top-left origin lands at the
    // page's top-left corner.
    let flip = Affine::new([PT_PER_PX, 0.0, 0.0, -PT_PER_PX, 0.0, f64::from(height_pt)]);
    let mut canvas = Canvas::new(flip);
    canvas.content.transform(pdf_matrix(flip));
    let mut walk = Walk::new(writer, page.faces, fonts, bounds);
    render_items(
        &page.list.items,
        page.list,
        Affine::IDENTITY,
        &mut canvas,
        &mut walk,
    )
    .map_err(|e| e.on(page_no))?;
    let (undrawn, runs, links) = walk.finish();
    Ok(PendingPage {
        canvas,
        width_pt,
        height_pt,
        undrawn,
        runs,
        links,
    })
}

impl PendingPage {
    /// The slide's size in points.
    pub(crate) fn size_pt(&self) -> (f32, f32) {
        (self.width_pt, self.height_pt)
    }

    /// Write the text layer over the walked page and fold what it could
    /// not carry into the page's counts. Called once, before the canvas
    /// is closed either as a page or as a form.
    fn close(&mut self, page_no: usize, embedded: &Embedded, undrawn: &mut Vec<Undrawn>) {
        let mut skipped = 0;
        write_runs(&mut self.canvas, &self.runs, embedded, &mut skipped);
        if skipped > 0 {
            *self.undrawn.entry(UndrawnKind::Text).or_insert(0) += skipped;
        }
        undrawn.extend(self.undrawn.iter().map(|(kind, count)| Undrawn {
            page: page_no,
            kind: *kind,
            count: *count,
        }));
    }
}

/// Write a walked page as the page object `page_id` under `parent`, at
/// the slide's own size, its links pointing into `pages` (the page object
/// each slide became, in the order the slides were given).
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish_page(
    writer: &mut Writer,
    page_no: usize,
    mut pending: PendingPage,
    page_id: Ref,
    parent: Ref,
    embedded: &Embedded,
    pages: &[Ref],
    anchors: &[&[&str]],
    undrawn: &mut Vec<Undrawn>,
) {
    pending.close(page_no, embedded, undrawn);
    let content_id = writer.flate_stream(&pending.canvas.take_content());
    let annotations = write_links(
        writer,
        &pending.links,
        page_no,
        pages,
        anchors,
        pending.height_pt,
    );
    let mut page = writer.pdf.page(page_id);
    page.parent(parent)
        .media_box(Rect::new(0.0, 0.0, pending.width_pt, pending.height_pt))
        .contents(content_id);
    if !annotations.is_empty() {
        page.annotations(annotations);
    }
    pending.canvas.write_resources(page.resources());
    page.finish();
}

/// Write a walked page as a form XObject, for a handout sheet to place.
///
/// Its bounding box is the slide at its own size in points, with the
/// origin at the slide's bottom left: the canvas already opens with the
/// pixel-to-point flip, so the content inside is in that space whether
/// it goes on a page of its own or on a sheet with others. A form carries
/// no annotations, so a slide's links stay on its own page and are not
/// placed on a sheet.
pub(crate) fn finish_form(
    writer: &mut Writer,
    page_no: usize,
    mut pending: PendingPage,
    embedded: &Embedded,
    undrawn: &mut Vec<Undrawn>,
) -> Ref {
    pending.close(page_no, embedded, undrawn);

    let deflated = deflate(&pending.canvas.take_content());
    let id = writer.alloc();
    let mut form = writer.pdf.form_xobject(id, &deflated);
    form.filter(Filter::FlateDecode);
    form.bbox(Rect::new(0.0, 0.0, pending.width_pt, pending.height_pt));
    pending.canvas.write_resources(form.resources());
    form.finish();
    id
}
