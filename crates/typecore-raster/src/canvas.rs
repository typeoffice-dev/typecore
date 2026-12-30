//! The walk over a display list: a target to draw into, and the painter
//! that draws each item into it.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_draw::{Coverage, DisplayList, EdgeMode, GlyphRun, Growth, Item, PathItem};
use typecore_font::{FontFace, OutlineCommand};
use typecore_image::{ImageError, PictureWork, SvgFonts, SvgLoss, SvgPicture};
use typecore_text::outline::run_outline;
use vello_cpu::color::PremulRgba8;
use vello_cpu::kurbo::{self, BezPath};
use vello_cpu::peniko::ImageAlphaType;
use vello_cpu::{Level, PixelMetadata, Pixmap, RenderContext, RenderSettings, Resources};

use crate::convert;
use crate::curves::{cut, tolerance};
use crate::error::RasterError;
use crate::image_cache::ImageCache;
use crate::outline::{Fit, line_fit, placed_width};
use crate::output::UndrawnPicture;
use crate::sampled;
use crate::{MAX_PIXELS, MAX_SIDE};

/// A pixel area being drawn into.
pub(crate) struct Target {
    pub(crate) ctx: RenderContext,
    pub(crate) width: u16,
    pub(crate) height: u16,
}

impl Target {
    /// A transparent target `width` by `height` pixels.
    pub(crate) fn new(width: u32, height: u32) -> Result<Self, RasterError> {
        let too_large = RasterError::TooLarge {
            width: u64::from(width),
            height: u64::from(height),
        };
        if width == 0
            || height == 0
            || width > MAX_SIDE
            || height > MAX_SIDE
            || u64::from(width) * u64::from(height) > MAX_PIXELS
        {
            return Err(too_large);
        }
        let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
            return Err(too_large);
        };
        let settings = RenderSettings {
            level: level(),
            num_threads: threads(u64::from(width) * u64::from(height)),
        };
        Ok(Self {
            ctx: RenderContext::new_with(w, h, settings),
            width: w,
            height: h,
        })
    }

    /// The drawn pixels.
    pub(crate) fn finish(mut self) -> Pixmap {
        let mut pixmap = Pixmap::new(self.width, self.height);
        self.ctx.flush();
        self.ctx.render(&mut pixmap, &mut Resources::new());
        pixmap
    }
}

/// The engine's level: wasm32's simd128, which gives the scalar level's pixels on every deck of
/// `testing/consistency` and draws the web viewer's layers about three times faster; the scalar
/// level on every other target, whose SIMD level a machine detects is not measured yet.
#[cfg(target_arch = "wasm32")]
fn level() -> Level {
    Level::new()
}

/// The fewest pixels a target is drawn on worker threads for: a smaller one, such as most
/// of the buffers a filter draws its group into, costs more to start the workers for than
/// they save.
#[cfg(not(target_arch = "wasm32"))]
const MIN_THREADED_PIXELS: u64 = 1 << 20;

/// The engine's worker threads for a target of `pixels`: up to one fewer than the machine's
/// cores and at most 7, none for a small target. The engine's threaded dispatcher gives the
/// pixels its single-threaded one gives: the 203 slides of `testing/feature-deck` drawn at
/// scale 2.418 hash the same with 0, 3 and 7 workers. `testing/consistency` draws at scale 1,
/// below the threshold, so it does not reach the threaded dispatcher.
#[cfg(not(target_arch = "wasm32"))]
fn threads(pixels: u64) -> u16 {
    if pixels < MIN_THREADED_PIXELS {
        return 0;
    }
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    // At most 7, so the cast is exact.
    cores.saturating_sub(1).min(7) as u16
}

/// wasm32 has no threads to draw on.
#[cfg(target_arch = "wasm32")]
fn threads(_pixels: u64) -> u16 {
    0
}

/// The engine's level: wasm32's simd128 (see its own), the scalar level elsewhere.
#[cfg(not(target_arch = "wasm32"))]
fn level() -> Level {
    Level::fallback()
}

/// A pixmap of the premultiplied pixels `data`, `width` by `height` in row-major order;
/// `may_have_transparency` is false only when every pixel is opaque.
pub(crate) fn premultiplied_pixmap(
    data: &[PremulRgba8],
    width: u16,
    height: u16,
    may_have_transparency: bool,
) -> Pixmap {
    let bytes = data.iter().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
    let metadata = PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, may_have_transparency);
    Pixmap::from_parts(bytes, width, height, metadata)
}

/// A pixmap of the premultiplied pixel bytes `bytes` (red, green, blue, alpha a pixel),
/// `width` by `height` in row-major order; `may_have_transparency` is false only when every
/// pixel is opaque.
pub(crate) fn premultiplied_pixmap_of_bytes(
    bytes: Vec<u8>,
    width: u16,
    height: u16,
    may_have_transparency: bool,
) -> Pixmap {
    let metadata = PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, may_have_transparency);
    Pixmap::from_parts(bytes, width, height, metadata)
}

/// What a walk keeps while it draws: the faces glyph runs are drawn from,
/// pictures decoded so far, and what SVG pictures lost.
pub(crate) struct Painter<'f> {
    faces: &'f [Arc<FontFace>],
    /// The caller's decoded pictures kept between calls, if it passed one.
    pub(crate) cache: Option<&'f ImageCache>,
    /// Decoded pictures, keyed by where their bytes live, so a picture
    /// drawn twice is decoded once. Released with the painter.
    pub(crate) pixmaps: BTreeMap<(usize, usize), Arc<Pixmap>>,
    /// SVG pictures read so far, keyed the same way.
    pub(crate) svgs: BTreeMap<(usize, usize), Arc<SvgPicture>>,
    /// The faces SVG pictures set their text in, loaded on first use.
    svg_fonts: Option<SvgFonts>,
    losses: Vec<SvgLoss>,
    /// The pictures that did not decode, each its frame on the target in pixels.
    pub(crate) undrawn: Vec<UndrawnPicture>,
    /// Pictures that did not decode in this call, keyed by where their bytes live.
    pub(crate) failed: BTreeMap<(usize, usize), ImageError>,
    /// What is left to the pictures not decoded yet.
    pub(crate) work: PictureWork,
    /// How many picture files were decoded or read, each once.
    pub(crate) decoded: usize,
    /// How many SVG pictures were drawn into a print raster, and
    /// how many were taken from the print raster cache.
    pub(crate) printed: (usize, usize),
    /// How many warp sources were drawn into a buffer, and how many were taken from the
    /// warp source cache instead, drawn by an earlier call.
    pub(crate) warped: (usize, usize),
    /// The fit of the line the items being drawn are moved with
    /// (`typecore_draw::Snap`): every point they draw goes through its
    /// map, and a line drawn on the pixels takes the fit itself.
    pub(crate) fit: Option<Fit>,
}

impl<'f> Painter<'f> {
    pub(crate) fn new(faces: &'f [Arc<FontFace>]) -> Self {
        Self {
            faces,
            cache: None,
            pixmaps: BTreeMap::new(),
            svgs: BTreeMap::new(),
            svg_fonts: None,
            losses: Vec::new(),
            undrawn: Vec::new(),
            failed: BTreeMap::new(),
            work: PictureWork::default(),
            decoded: 0,
            printed: (0, 0),
            warped: (0, 0),
            fit: None,
        }
    }

    /// The faces glyph runs are drawn from.
    pub(crate) fn faces(&self) -> &[Arc<FontFace>] {
        self.faces
    }

    /// What SVG pictures lost, each kind once, the pictures that did not decode, how many
    /// picture files were decoded or read, the print rasters drawn and reused, and the warp
    /// sources drawn and reused.
    pub(crate) fn finish(mut self) -> Finished {
        self.losses.sort();
        self.losses.dedup();
        Finished {
            losses: self.losses,
            undrawn: self.undrawn,
            counts: (self.decoded, self.printed, self.warped),
        }
    }

    pub(crate) fn lose(&mut self, losses: &[SvgLoss]) {
        self.losses.extend_from_slice(losses);
    }

    /// The faces of the list's glyph runs, as the font files an SVG
    /// picture's text is set in.
    pub(crate) fn svg_fonts(&mut self) -> SvgFonts {
        if let Some(fonts) = &self.svg_fonts {
            return fonts.clone();
        }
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

    /// `at` with the map of the line the items are moved with, if any.
    pub(crate) fn moved(&self, at: kurbo::Affine) -> kurbo::Affine {
        self.fit.map_or(at, |fit| fit.map * at)
    }

    /// `items`, bottom first, through `at` (their space to the target's
    /// pixels), their faces and images `list`'s.
    pub(crate) fn items(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        items: &[Item],
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        for item in items {
            match item {
                Item::Path(p) => self.path(target, list, p, at)?,
                Item::Glyphs(run) => self.glyphs(target, list, run, at)?,
                Item::Picture(picture) => self.picture(target, list, picture, self.moved(at))?,
                Item::Group(group) => self.group(target, list, group, at)?,
                Item::Warp(warp) => self.warp(target, list, warp, at)?,
            }
        }
        Ok(())
    }

    fn path(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        p: &PathItem,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        let path = convert::path(&p.path);
        let crisp = p.edges == EdgeMode::Crisp;
        let frame = p
            .frame
            .map(|f| kurbo::Rect::new(f.x, f.y, f.right(), f.bottom()));
        if p.stroke_first {
            if let Some(stroke) = &p.stroke {
                self.stroke(
                    target,
                    list,
                    &path,
                    stroke,
                    at,
                    (p.edges, frame, p.growth.as_deref()),
                )?;
            }
            if let Some(fill) = &p.fill {
                self.fill(target, list, &path, fill, self.moved(at), crisp)?;
            }
        } else {
            if let Some(fill) = &p.fill {
                self.fill(target, list, &path, fill, self.moved(at), crisp)?;
            }
            if let Some(stroke) = &p.stroke {
                self.stroke(
                    target,
                    list,
                    &path,
                    stroke,
                    at,
                    (p.edges, frame, p.growth.as_deref()),
                )?;
            }
        }
        Ok(())
    }

    /// `path` filled with `fill` through `at`.
    pub(crate) fn fill(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        path: &BezPath,
        fill: &typecore_draw::Fill,
        at: kurbo::Affine,
        crisp: bool,
    ) -> Result<(), RasterError> {
        if !self.set_paint(target, list, &fill.paint, at)? {
            return Ok(());
        }
        let ctx = &mut target.ctx;
        ctx.set_fill_rule(convert::fill_rule(fill.rule));
        if crisp {
            let device = snapped(path, at);
            let size = (target.width, target.height);
            fill_crisp(ctx, &cut(&device, kurbo::Affine::IDENTITY, size), at);
        } else {
            ctx.set_transform(at);
            ctx.fill_path(&cut(path, at, (target.width, target.height)));
        }
        Ok(())
    }

    /// `path` stroked with `stroke` through `at`, its edges drawn by the
    /// mode given beside the box a crisp or inset line is fitted to.
    fn stroke(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        path: &BezPath,
        stroke: &typecore_draw::Stroke,
        at: kurbo::Affine,
        (edges, frame, growth): (EdgeMode, Option<kurbo::Rect>, Option<&Growth>),
    ) -> Result<(), RasterError> {
        if !self.set_paint(target, list, &stroke.paint, at)? {
            return Ok(());
        }
        let mut style = convert::stroke(stroke);
        let sampled = stroke.coverage == Coverage::Eighths;
        // A crisp, anchored, outside or inset stroke is drawn on the
        // target's pixels as PowerPoint draws an outline, a connector, a
        // picture's line or an inset line (`crate::outline`), by the fit of
        // the line it is moved with when there is one; a map scaling the
        // axes apart draws it smooth.
        let on_target = match (edges, self.fit) {
            (EdgeMode::Smooth | EdgeMode::Whole, _) => None,
            (_, Some(fit)) => Some(fit),
            (_, None) => line_fit(edges, path, style.width, at, frame),
        };
        let ctx = &mut target.ctx;
        match on_target {
            Some(fit) => {
                // A crisp outline whose geometry does not stretch with its
                // frame is laid out again in the moved box.
                let regrown = match (edges, growth, frame) {
                    (EdgeMode::Crisp, Some(g), Some(f)) => fit
                        .regrown(
                            path,
                            (&convert::path(&g.wider), &convert::path(&g.taller)),
                            at,
                            f,
                        )
                        .map(|device| (device, fit.style(&style))),
                    _ => None,
                };
                let (device, mut target_style) =
                    regrown.unwrap_or_else(|| fit.stroke(path, &style, at));
                // A sampled line whose width lies halfway between two whole
                // widths takes the lower one where the band about it is placed
                // by the upper: PowerPoint 16.114 draws a 6 pt line at 330 dpi
                // (27.5 device pixels) 27 pixels wide about a pixel's edge
                // (`testing/powerpoint-probes/axis-edges`, `residue2`).
                if sampled && !fit.stretched {
                    target_style.width = (style.width * fit.scale - 0.5).ceil().max(1.0);
                }
                let through = fit.drawn_through();
                let paint = *ctx.paint_transform();
                ctx.set_paint_transform(through.inverse() * at * paint);
                draw_stroke(target, through, target_style, &device, sampled);
            }
            None => {
                // A stroke moved with a line drawn on the pixels goes
                // through the line's map at a width the map leaves alone.
                match self.fit.and_then(|fit| fit.moved_stroke(path, &style, at)) {
                    Some((device, moved)) => {
                        let paint = *ctx.paint_transform();
                        ctx.set_paint_transform(at * paint);
                        draw_stroke(target, kurbo::Affine::IDENTITY, moved, &device, sampled);
                    }
                    None => {
                        let through = self.moved(at);
                        style.width = placed_width(edges, style.width, through, sampled);
                        if style.width > 0.0 {
                            draw_stroke(target, through, style, path, sampled);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// A glyph run: the outlines of its glyphs from its face, filled and
    /// stroked as the run is.
    fn glyphs(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        run: &GlyphRun,
        at: kurbo::Affine,
    ) -> Result<(), RasterError> {
        let index = run.face().index();
        let face = self.faces.get(index).ok_or(RasterError::NoFace(index))?;
        let outline = run_path(run, face);
        if outline.elements().is_empty() {
            return Ok(());
        }
        if let Some(fill) = &run.fill {
            self.fill(target, list, &outline, fill, self.moved(at), false)?;
        }
        if let Some(stroke) = &run.stroke {
            // A line round the letters is whole pixels wide; the strokes that
            // embolden a face without a bold of its own are as wide as they
            // state.
            let edges = match stroke.coverage {
                Coverage::Eighths => EdgeMode::Whole,
                Coverage::Area => EdgeMode::Smooth,
            };
            self.stroke(target, list, &outline, stroke, at, (edges, None, None))?;
        }
        Ok(())
    }
}

/// `path` stroked with `style` through `at`: anti-aliased by area, or, when
/// `sampled`, each pixel painted by how many of the eight samples
/// `crate::sampled` places the stroke's outline holds.
fn draw_stroke(
    target: &mut Target,
    at: kurbo::Affine,
    style: kurbo::Stroke,
    path: &BezPath,
    sampled: bool,
) {
    // A dash pattern too dense to stroke within `sampled::MAX_DASHES` is
    // drawn as its solid line at the share of the pattern the dashes cover,
    // before any stroker sees it: PowerPoint 16.114 draws a pattern far
    // finer than a pixel at that density (`testing/powerpoint-probes/
    // axis-edges`, `dense`: a 1:1 pattern of 0.1 % to 0.001 % of the width
    // half the solid line's ink, a 1:3 one a quarter).
    if !sampled::dashes_bounded(path, &style) {
        let duty = sampled::duty(&style);
        let mut solid = style;
        solid.dash_pattern.clear();
        solid.dash_offset = 0.0;
        target
            .ctx
            .push_layer(None, None, Some(duty as f32), None, None);
        draw_stroke(target, at, solid, path, sampled);
        target.ctx.pop_layer();
        return;
    }
    // A line whose outline exceeds the sampled scan's bounds
    // (`crate::sampled`) is covered by area.
    let runs = if sampled {
        let outline = at
            * kurbo::stroke(
                path.iter(),
                &style,
                &kurbo::StrokeOpts::default(),
                STROKE_TOLERANCE,
            );
        sampled::runs(&outline, target.width, target.height)
    } else {
        None
    };
    let ctx = &mut target.ctx;
    let Some(runs) = runs else {
        // A map onto a point leaves nothing to draw.
        let Some(tolerance) = tolerance(path, at) else {
            return;
        };
        ctx.set_transform(at);
        let options = kurbo::StrokeOpts::default();
        let outline = kurbo::stroke(path.iter(), &style, &options, tolerance);
        ctx.set_fill_rule(vello_cpu::peniko::Fill::NonZero);
        ctx.fill_path(&cut(&outline, at, (target.width, target.height)));
        return;
    };
    // The runs of each level as one path of whole-pixel rectangles, filled
    // aliased at the level's opacity.
    let paint = *ctx.paint_transform();
    ctx.set_paint_transform(at * paint);
    ctx.set_transform(kurbo::Affine::IDENTITY);
    ctx.set_fill_rule(vello_cpu::peniko::Fill::NonZero);
    ctx.set_aliasing_threshold(Some(CRISP));
    for level in 1..=8u8 {
        let mut cells = BezPath::new();
        for &(_, y, x0, x1) in runs.iter().filter(|r| r.0 == level) {
            let r = kurbo::Rect::new(
                f64::from(x0),
                f64::from(y),
                f64::from(x1),
                f64::from(y) + 1.0,
            );
            cells.extend(kurbo::Shape::path_elements(&r, 0.1));
        }
        if cells.elements().is_empty() {
            continue;
        }
        let opacity = sampled::opacity(level);
        if opacity < 1.0 {
            ctx.push_layer(None, None, Some(opacity), None, None);
            ctx.fill_path(&cells);
            ctx.pop_layer();
        } else {
            ctx.fill_path(&cells);
        }
    }
    ctx.set_aliasing_threshold(None);
}

/// How finely a sampled stroke's outline follows its curves, in the
/// stroke's own units.
const STROKE_TOLERANCE: f64 = 0.01;

/// The aliasing threshold of a crisp edge: a pixel is painted whole when
/// the shape covers more than half of it. A crisp area's points are first
/// moved to whole pixels ([`snapped`]), so an edge along an axis covers a
/// pixel wholly or not at all and the threshold decides only a slanted or
/// curved edge.
pub(crate) const CRISP: u8 = 128;

/// `path` mapped through `at` onto the target, each point moved to the
/// pixel edge that keeps exactly the pixels whose centres the original
/// edge enclosed: an edge at `x` becomes `floor(x + 0.5)`, so a centre on
/// a rectangle's left or top edge is outside and one on its right or
/// bottom edge inside, as PowerPoint draws it
/// (`testing/powerpoint-probes/axis-edges`). A rectangle's coverage then is
/// the centre rule `EdgeMode::Crisp` states, which a coverage threshold
/// alone does not give where an edge runs through a pixel's corner on both
/// axes.
pub(crate) fn snapped(path: &BezPath, at: kurbo::Affine) -> BezPath {
    let snap = |p: kurbo::Point| {
        let q = at * p;
        kurbo::Point::new((q.x + 0.5).floor(), (q.y + 0.5).floor())
    };
    path.elements()
        .iter()
        .map(|el| match *el {
            kurbo::PathEl::MoveTo(p) => kurbo::PathEl::MoveTo(snap(p)),
            kurbo::PathEl::LineTo(p) => kurbo::PathEl::LineTo(snap(p)),
            kurbo::PathEl::QuadTo(c, p) => kurbo::PathEl::QuadTo(snap(c), snap(p)),
            kurbo::PathEl::CurveTo(c1, c2, p) => {
                kurbo::PathEl::CurveTo(snap(c1), snap(c2), snap(p))
            }
            kurbo::PathEl::ClosePath => kurbo::PathEl::ClosePath,
        })
        .collect()
}

/// Fills `device`, a path already on the target's pixels, with the paint
/// set for an item drawn through `at`: the paint keeps its place in the
/// item's space.
fn fill_crisp(ctx: &mut RenderContext, device: &BezPath, at: kurbo::Affine) {
    let paint = *ctx.paint_transform();
    ctx.set_paint_transform(at * paint);
    ctx.set_transform(kurbo::Affine::IDENTITY);
    ctx.set_aliasing_threshold(Some(CRISP));
    ctx.fill_path(device);
    ctx.set_aliasing_threshold(None);
}

/// The outlines of `run`'s glyphs drawn in `face`, in the run's user space
/// (`typecore_text::outline::run_outline`, the outline every backend
/// draws).
pub(crate) fn run_path(run: &GlyphRun, face: &FontFace) -> BezPath {
    let p = |x: f64, y: f64| kurbo::Point::new(x, y);
    let mut out = BezPath::new();
    for command in run_outline(run, face) {
        match command {
            OutlineCommand::MoveTo(x, y) => out.move_to(p(x, y)),
            OutlineCommand::LineTo(x, y) => out.line_to(p(x, y)),
            OutlineCommand::QuadTo(cx, cy, x, y) => out.quad_to(p(cx, cy), p(x, y)),
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                out.curve_to(p(c1x, c1y), p(c2x, c2y), p(x, y));
            }
            OutlineCommand::Close => out.close_path(),
        }
    }
    out
}

/// Where `bytes` live, as a key for a cache that lives no longer than the
/// display list holding them.
pub(crate) fn bytes_key(bytes: &Arc<[u8]>) -> (usize, usize) {
    (Arc::as_ptr(bytes).cast::<u8>() as usize, bytes.len())
}

/// What a painter leaves once its drawing is done.
pub(crate) struct Finished {
    pub(crate) losses: Vec<SvgLoss>,
    pub(crate) undrawn: Vec<UndrawnPicture>,
    pub(crate) counts: (usize, (usize, usize), (usize, usize)),
}
