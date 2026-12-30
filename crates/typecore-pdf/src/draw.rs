//! The walk over a display list: each item written into a canvas, groups
//! clipped, masked and faded, glyph runs drawn as their outlines and
//! planned for the text layer, links placed over what they draw.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_writer::types::BlendMode;
use pdf_writer::{Content, Name, Ref};
use typecore_draw::{
    Affine, Clip, Coverage, DisplayList, EdgeMode, FillRule, GlyphRun, Group, ImageData, Item,
    Link, Mask, MaskKind, Path, PathBuilder, PathEl, PathItem, Point, Rect, Stroke, Surface, Warp,
};
use typecore_font::{FontFace, OutlineCommand};
use typecore_image::{PictureWork, SvgFonts, SvgPicture};
use typecore_text::outline::{MissingFace, covering, link_box, run_outline};

use crate::UndrawnKind;
use crate::error::PageError;
use crate::fonts::Fonts;
use crate::images::{read_svg_picture, render_picture};
use crate::links::PlacedLink;
use crate::page::{Canvas, GroupColor, SoftMask, pdf_matrix, pdf_rect, write_form};
use crate::paths::{emit_path, render_path};
use crate::raster::{PAGE_PIXELS, render_rasterized, render_solid};
use crate::text::{PlannedRun, plan_run};
use crate::writer::Writer;

/// What the walk of one page keeps beside the canvas it writes to.
pub(crate) struct Walk<'w, 'f> {
    pub(crate) writer: &'w mut Writer,
    /// The faces the page's glyph runs are drawn from.
    pub(crate) faces: &'f [Arc<FontFace>],
    fonts: &'w mut Fonts,
    undrawn: BTreeMap<UndrawnKind, usize>,
    runs: Vec<PlannedRun>,
    links: Vec<PlacedLink>,
    /// SVG pictures read so far on this page, keyed by where their bytes
    /// live: none for a document that does not read. Released with the walk.
    svgs: BTreeMap<(usize, usize), Option<Arc<SvgPicture>>>,
    /// What is left to the page's pictures, and whether there was enough for each raster
    /// picture met so far, by the same key.
    pub(crate) work: PictureWork,
    opened: BTreeMap<(usize, usize), bool>,
    /// The pixels left to the page's filtered groups ([`crate::raster`]).
    pub(crate) raster_pixels: f64,
    svg_fonts: Option<SvgFonts>,
    /// Above zero inside a pattern cell, a mask or a filter's image, where
    /// what is drawn is not where it lands on the page: no text layer and
    /// no link is planned there.
    hidden: usize,
    /// The page's box in its px, what a picture's print raster is cut to.
    pub(crate) page: Rect,
    /// How many px of the page a unit of the space drawn in is wide or tall, the more of the two: 1
    /// on the page itself, else what a pattern lays its cell out by.
    pub(crate) unit: f64,
}

impl<'w, 'f> Walk<'w, 'f> {
    pub(crate) fn new(
        writer: &'w mut Writer,
        faces: &'f [Arc<FontFace>],
        fonts: &'w mut Fonts,
        page: Rect,
    ) -> Self {
        Self {
            writer,
            faces,
            fonts,
            undrawn: BTreeMap::new(),
            runs: Vec::new(),
            links: Vec::new(),
            svgs: BTreeMap::new(),
            work: PictureWork::default(),
            opened: BTreeMap::new(),
            raster_pixels: PAGE_PIXELS,
            svg_fonts: None,
            hidden: 0,
            page,
            unit: 1.0,
        }
    }

    /// What was left out, the text layer's runs and the links, in the
    /// order they were met.
    pub(crate) fn finish(
        self,
    ) -> (
        BTreeMap<UndrawnKind, usize>,
        Vec<PlannedRun>,
        Vec<PlacedLink>,
    ) {
        (self.undrawn, self.runs, self.links)
    }

    /// Count `count` things an SVG picture held that were not drawn.
    pub(crate) fn lose_svg(&mut self, count: usize) {
        if count > 0 {
            *self.undrawn.entry(UndrawnKind::SvgPicture).or_insert(0) += count;
        }
    }

    /// Count a picture whose file did not decode, written as a box.
    pub(crate) fn lose_picture(&mut self) {
        *self.undrawn.entry(UndrawnKind::Picture).or_insert(0) += 1;
    }

    /// Whether the page has enough left to read the raster picture `image`, whose bytes live at
    /// `key`. It is taken once for a picture, whether or not another page has written it.
    pub(crate) fn opens(&mut self, key: (usize, usize), image: &ImageData) -> bool {
        let work = &mut self.work;
        *self
            .opened
            .entry(key)
            .or_insert_with(|| work.open(image).is_some())
    }

    /// The SVG picture `image` as a display list, read on first use, its
    /// text set in the page's faces; `None` for a document that does not read, or that the page
    /// has not enough left to draw again.
    pub(crate) fn svg_picture(&mut self, image: &ImageData) -> Option<Arc<SvgPicture>> {
        let key = (
            Arc::as_ptr(&image.bytes).cast::<u8>() as usize,
            image.bytes.len(),
        );
        if let Some(found) = self.svgs.get(&key) {
            return found
                .as_ref()
                .filter(|svg| self.work.draw_again(svg))
                .cloned();
        }
        let fonts = match &self.svg_fonts {
            Some(fonts) => fonts.clone(),
            None => {
                let mut files: Vec<Arc<Vec<u8>>> = Vec::new();
                for face in self.faces {
                    let data = face.shared_data();
                    if !files.iter().any(|f| Arc::ptr_eq(f, &data)) {
                        files.push(data);
                    }
                }
                let fonts = SvgFonts::new(&files);
                self.svg_fonts = Some(fonts.clone());
                fonts
            }
        };
        let read = read_svg_picture(image, &fonts, &mut self.work)
            .ok()
            .map(Arc::new);
        if let Some(read) = &read {
            self.lose_svg(read.losses.len());
        }
        self.svgs.insert(key, read.clone());
        read
    }

    /// Place `link` over `area`, a box in page px; a link that runs code
    /// is refused, and an action to run is left out.
    fn link(&mut self, link: &Link, area: Rect) -> Result<(), PageError> {
        if self.hidden > 0 {
            return Ok(());
        }
        if link.runs_code()
            && let Link::Url(url) | Link::File(url) | Link::Document { path: url, .. } = link
        {
            return Err(PageError::UnsafeLink(url.as_str().to_owned()));
        }
        // A PDF reader may launch what a link names; an action the deck asks
        // to run (a program, a macro, an OLE verb) is never written.
        if matches!(link, Link::Run(_)) {
            return Ok(());
        }
        self.links.push(PlacedLink {
            area,
            link: link.clone(),
        });
        Ok(())
    }
}

pub(crate) fn no_face(MissingFace(index): MissingFace) -> PageError {
    PageError::NoFace(index)
}

/// Draw `items`, their faces the page's and their images `scope`'s, under
/// `at` (their space to the page's px).
pub(crate) fn render_items(
    items: &[Item],
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    for item in items {
        match item {
            Item::Path(p) => render_path(p, scope, at, canvas, walk)?,
            Item::Glyphs(run) => render_run(run, scope, at, canvas, walk)?,
            Item::Picture(picture) => render_picture(picture, scope, at, canvas, walk)?,
            Item::Group(group) => render_group(group, scope, at, canvas, walk)?,
            Item::Warp(warp) => render_warp(warp, scope, at, canvas, walk)?,
        }
    }
    Ok(())
}

/// `commands` as a display list path; `None` for none.
fn outline_path(commands: &[OutlineCommand]) -> Option<Path> {
    let els: Vec<PathEl> = commands
        .iter()
        .map(|c| match *c {
            OutlineCommand::MoveTo(x, y) => PathEl::MoveTo(Point::new(x, y)),
            OutlineCommand::LineTo(x, y) => PathEl::LineTo(Point::new(x, y)),
            OutlineCommand::QuadTo(cx, cy, x, y) => {
                PathEl::QuadTo(Point::new(cx, cy), Point::new(x, y))
            }
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                PathEl::CubicTo(Point::new(c1x, c1y), Point::new(c2x, c2y), Point::new(x, y))
            }
            OutlineCommand::Close => PathEl::Close,
        })
        .collect();
    // A face's outline starts each contour with a move and holds finite
    // points; one that does not draws nothing.
    Path::new(els).ok()
}

/// A glyph run: its outlines drawn as a path filled and stroked as the
/// run is, its text planned for the layer, its link placed over it.
fn render_run(
    run: &GlyphRun,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let index = run.face().index();
    let face = walk.faces.get(index).ok_or(PageError::NoFace(index))?;
    let face = face.clone();
    render_run_in(run, &face, scope, at, canvas, walk)
}

/// [`render_run`] set in `face`, whatever face the run names: a run the writer makes itself
/// (the words of a picture that cannot be shown) in a face the caller gave.
pub(crate) fn render_run_in(
    run: &GlyphRun,
    face: &Arc<FontFace>,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let face = face.clone();
    let commands = run_outline(run, &face);
    if let Some(path) = outline_path(&commands) {
        let to_page = canvas.base.then(at);
        let item = PathItem {
            path,
            fill: run.fill.clone(),
            stroke: run.stroke.clone().map(|s| in_whole_points(s, to_page)),
            stroke_first: false,
            edges: EdgeMode::Smooth,
            frame: None,
            growth: None,
        };
        render_path(&item, scope, at, canvas, walk)?;
    }
    if walk.hidden == 0 && !run.glyphs().is_empty() {
        if run.text_layer {
            let planned = plan_run(run, &face, at, walk.fonts);
            walk.runs.push(planned);
        }
        if let (Some(link), Some(bounds)) = (&run.link, link_box(run, &face)) {
            walk.link(link, at.covering(bounds))?;
        }
    }
    Ok(())
}

/// `stroke`, the line round a run's letters, as wide as PowerPoint writes it: whole points of the
/// page `to_page` maps the run onto, at least one, where a path's line is as wide as it states. The
/// stroke that emboldens a face without a bold of its own keeps its width.
///
/// PowerPoint 16.114 wrote every width from 0 to 1 pt as 1 pt and 1.5 pt as 2 round letters
/// (`testing/powerpoint-probes/text-outline-width`).
fn in_whole_points(stroke: Stroke, to_page: Affine) -> Stroke {
    let [a, b, c, d, ..] = to_page.matrix();
    match stroke.coverage {
        Coverage::Eighths => stroke.whole(libm::sqrt((a * d - b * c).abs())),
        Coverage::Area => stroke,
    }
}

/// Draw one group. A filter sends the whole group to the raster backend, and so does an item added
/// to the others: PDF has no blend mode that sums two drawings.
/// A clip clips the group's items; an opacity below one or a mask draws
/// the items into an isolated transparency group and composites that
/// once, so overlapping items do not show through each other and a mask
/// covers the group as one.
fn render_group(
    group: &Group,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let inner = at.then(group.transform);
    if let Some(link) = &group.link
        && walk.hidden == 0
    {
        let area = match &group.filter {
            Some(filter) => Some(filter.region()),
            None => covering(&group.items, walk.faces).map_err(no_face)?,
        };
        let area = match (area, group.link_area) {
            (Some(drawn), Some(own)) => Some(drawn.union(own)),
            (drawn, own) => drawn.or(own),
        };
        if let Some(area) = area {
            walk.link(link, inner.covering(area))?;
        }
    }
    let opacity = group.opacity.get() as f32;
    if opacity <= 0.0 {
        return Ok(());
    }
    if group.filter.is_some() || group.adds() {
        return render_rasterized(group, scope, at, canvas, walk);
    }
    let mask = match &group.mask {
        Some(mask) => Some(SoftMask {
            form: mask_form(mask, scope, inner, canvas.base, walk)?,
            luminosity: mask.kind == MaskKind::Luminance,
        }),
        None => None,
    };
    let layered = opacity < 1.0 || mask.is_some();
    if !layered && group.clip.is_none() {
        return render_items(&group.items, scope, inner, canvas, walk);
    }
    canvas.content.save_state();
    if let Some(clip) = &group.clip {
        apply_clip(clip, inner, &mut canvas.content);
    }
    let drawn = if layered {
        transparency_group(group, scope, inner, canvas.base, walk).map(|form| {
            let gs = canvas.ext_g_state(walk.writer, opacity, opacity, BlendMode::Normal, mask);
            let name = canvas.x_object(form);
            canvas
                .content
                .set_parameters(Name(gs.as_bytes()))
                .x_object(Name(name.as_bytes()));
        })
    } else {
        render_items(&group.items, scope, inner, canvas, walk)
    };
    canvas.content.restore_state();
    drawn
}

/// A warp. A sheet's source is drawn once into a form in its own space, then for each cell that
/// form under the cell's map, clipped to the cell's target triangle, and the cell's shade over it.
/// A solid is drawn into pixels: a page has no way to tell which of its planes is nearest.
fn render_warp(
    warp: &Warp,
    scope: &DisplayList,
    at: Affine,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let cells = match warp.surface() {
        Surface::Sheet(cells) => cells,
        Surface::Solid(_) => return render_solid(warp, scope, at, canvas, walk),
    };
    if cells.is_empty() {
        return Ok(());
    }
    // The form is drawn under each cell's map on top of the page's own, so its default
    // space is the source's: patterns inside it are placed from there.
    let mut inner = Canvas::new(Affine::IDENTITY);
    hidden(walk, |walk| {
        render_group(warp.source(), scope, Affine::IDENTITY, &mut inner, walk)
    })?;
    let form = write_form(
        walk.writer,
        inner,
        pdf_rect(warp.area()),
        GroupColor::Parent,
    );
    let name = canvas.x_object(form);
    for cell in cells {
        let Some(map) = cell.map() else {
            continue;
        };
        let mut b = PathBuilder::new();
        b.move_to(cell.to[0].x, cell.to[0].y)
            .line_to(cell.to[1].x, cell.to[1].y)
            .line_to(cell.to[2].x, cell.to[2].y)
            .close();
        let Ok(triangle) = b.finish() else {
            continue;
        };
        let content = &mut canvas.content;
        content.save_state();
        emit_path(&triangle, Some(at), content);
        content.clip_nonzero();
        content.end_path();
        content.transform(pdf_matrix(at.then(map)));
        content.x_object(Name(name.as_bytes()));
        content.restore_state();
        if cell.shade > 0.0 {
            let shade = cell.shade as f32;
            let gs = canvas.ext_g_state(walk.writer, shade, shade, BlendMode::Normal, None);
            let content = &mut canvas.content;
            content.save_state();
            content.set_parameters(Name(gs.as_bytes()));
            content.set_fill_rgb(0.0, 0.0, 0.0);
            emit_path(&triangle, Some(at), content);
            content.fill_nonzero();
            content.restore_state();
        }
    }
    Ok(())
}

/// The page box of what `items` draw under `at`, as a form's bounding box;
/// an empty box when they draw nothing.
// `pdf_writer::Rect` is written out: `typecore_draw::Rect`, the box the walk works in, holds the name.
fn bbox(items: &[Item], at: Affine, walk: &Walk<'_, '_>) -> Result<pdf_writer::Rect, PageError> {
    Ok(covering(items, walk.faces)
        .map_err(no_face)?
        .map_or(pdf_writer::Rect::new(0.0, 0.0, 0.0, 0.0), |r| {
            pdf_rect(at.covering(r))
        }))
}

/// Draw the group's items into a form XObject in the canvas's space and
/// return it.
fn transparency_group(
    group: &Group,
    scope: &DisplayList,
    at: Affine,
    base: Affine,
    walk: &mut Walk<'_, '_>,
) -> Result<Ref, PageError> {
    let mut inner = Canvas::new(base);
    render_items(&group.items, scope, at, &mut inner, walk)?;
    let bbox = bbox(&group.items, at, walk)?;
    Ok(write_form(walk.writer, inner, bbox, GroupColor::Parent))
}

/// Draw a mask's items into a form XObject, in the masked group's space.
fn mask_form(
    mask: &Mask,
    scope: &DisplayList,
    at: Affine,
    base: Affine,
    walk: &mut Walk<'_, '_>,
) -> Result<Ref, PageError> {
    let mut canvas = Canvas::new(base);
    walk.hidden += 1;
    let drawn = render_items(&mask.items, scope, at, &mut canvas, walk);
    walk.hidden -= 1;
    drawn?;
    let bbox = bbox(&mask.items, at, walk)?;
    Ok(write_form(walk.writer, canvas, bbox, GroupColor::Rgb))
}

/// Intersect the current clip with `clip`, its outline carried through
/// `at`.
fn apply_clip(clip: &Clip, at: Affine, content: &mut Content) {
    emit_path(&clip.path, Some(at), content);
    match clip.rule {
        FillRule::NonZero => content.clip_nonzero(),
        FillRule::EvenOdd => content.clip_even_odd(),
    };
    content.end_path();
}

/// Run `draw` with the text layer and links held off: what it draws does
/// not land where it is drawn (a pattern cell).
pub(crate) fn hidden<T>(
    walk: &mut Walk<'_, '_>,
    draw: impl FnOnce(&mut Walk<'_, '_>) -> Result<T, PageError>,
) -> Result<T, PageError> {
    walk.hidden += 1;
    let out = draw(walk);
    walk.hidden -= 1;
    out
}
