//! The walk over a display list: a target to draw into, and the painter
//! that draws each item into it.

use std::collections::BTreeMap;
use std::sync::Arc;

use slideglance_draw::{DisplayList, GlyphRun, Item, PathItem, Point};
use slideglance_font::{FontFace, OutlineCommand, glyph_outline};
use slideglance_image::{SvgFonts, SvgLoss, SvgPicture};
use vello_cpu::kurbo::{self, BezPath};
use vello_cpu::{Level, Pixmap, RenderContext, RenderSettings, Resources};

use crate::convert;
use crate::error::RasterError;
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
            // The scalar level on every target: the SIMD level a machine
            // detects may round differently.
            level: Level::fallback(),
            num_threads: 0,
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

/// What a walk keeps while it draws: the faces glyph runs are drawn from,
/// pictures decoded so far, and what SVG pictures lost.
pub(crate) struct Painter<'f> {
    faces: &'f [Arc<FontFace>],
    /// Decoded pictures, keyed by where their bytes live, so a picture
    /// drawn twice is decoded once. Released with the painter.
    pub(crate) pixmaps: BTreeMap<(usize, usize), Arc<Pixmap>>,
    /// SVG pictures read so far, keyed the same way.
    pub(crate) svgs: BTreeMap<(usize, usize), Arc<SvgPicture>>,
    /// The faces SVG pictures set their text in, loaded on first use.
    svg_fonts: Option<SvgFonts>,
    losses: Vec<SvgLoss>,
}

impl<'f> Painter<'f> {
    pub(crate) fn new(faces: &'f [Arc<FontFace>]) -> Self {
        Self {
            faces,
            pixmaps: BTreeMap::new(),
            svgs: BTreeMap::new(),
            svg_fonts: None,
            losses: Vec::new(),
        }
    }

    pub(crate) fn into_losses(mut self) -> Vec<SvgLoss> {
        self.losses.sort();
        self.losses.dedup();
        self.losses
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
                Item::Picture(picture) => self.picture(target, list, picture, at)?,
                Item::Group(group) => self.group(target, list, group, at)?,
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
        let crisp = p.edges == slideglance_draw::EdgeMode::Crisp;
        if p.stroke_first {
            if let Some(stroke) = &p.stroke {
                self.stroke(target, list, &path, stroke, at, crisp)?;
            }
            if let Some(fill) = &p.fill {
                self.fill(target, list, &path, fill, at, crisp)?;
            }
        } else {
            if let Some(fill) = &p.fill {
                self.fill(target, list, &path, fill, at, crisp)?;
            }
            if let Some(stroke) = &p.stroke {
                self.stroke(target, list, &path, stroke, at, crisp)?;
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
        fill: &slideglance_draw::Fill,
        at: kurbo::Affine,
        crisp: bool,
    ) -> Result<(), RasterError> {
        if !self.set_paint(target, list, &fill.paint, at)? {
            return Ok(());
        }
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_fill_rule(convert::fill_rule(fill.rule));
        ctx.set_aliasing_threshold(crisp.then_some(CRISP));
        ctx.fill_path(path);
        ctx.set_aliasing_threshold(None);
        Ok(())
    }

    fn stroke(
        &mut self,
        target: &mut Target,
        list: &DisplayList,
        path: &BezPath,
        stroke: &slideglance_draw::Stroke,
        at: kurbo::Affine,
        crisp: bool,
    ) -> Result<(), RasterError> {
        if !self.set_paint(target, list, &stroke.paint, at)? {
            return Ok(());
        }
        let ctx = &mut target.ctx;
        ctx.set_transform(at);
        ctx.set_stroke(convert::stroke(stroke));
        ctx.set_aliasing_threshold(crisp.then_some(CRISP));
        ctx.stroke_path(path);
        ctx.set_aliasing_threshold(None);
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
        let outline = run_outline(run, face);
        if outline.elements().is_empty() {
            return Ok(());
        }
        if let Some(fill) = &run.fill {
            self.fill(target, list, &outline, fill, at, false)?;
        }
        if let Some(stroke) = &run.stroke {
            self.stroke(target, list, &outline, stroke, at, false)?;
        }
        Ok(())
    }
}

/// The aliasing threshold of a crisp edge: a pixel is painted whole when
/// the shape covers more than half of it, which is when its centre is
/// inside for a straight edge.
pub(crate) const CRISP: u8 = 128;

/// The outlines of `run`'s glyphs drawn in `face`, in the run's user space:
/// each glyph at its place along the baseline, turned about its origin.
pub(crate) fn run_outline(run: &GlyphRun, face: &FontFace) -> BezPath {
    let origin = run.origin();
    let mut out = BezPath::new();
    for glyph in run.glyphs() {
        let map = slideglance_draw::Affine::translate(origin.x + glyph.x, origin.y + glyph.y)
            .then(slideglance_draw::Affine::rotate(glyph.rotate, 0.0, 0.0));
        let at = |x: f64, y: f64| {
            let p = map.apply(Point::new(x, y));
            kurbo::Point::new(p.x, p.y)
        };
        for command in glyph_outline(face, glyph.id, 0.0, 0.0, run.size()) {
            match command {
                OutlineCommand::MoveTo(x, y) => out.move_to(at(x, y)),
                OutlineCommand::LineTo(x, y) => out.line_to(at(x, y)),
                OutlineCommand::QuadTo(cx, cy, x, y) => out.quad_to(at(cx, cy), at(x, y)),
                OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    out.curve_to(at(c1x, c1y), at(c2x, c2y), at(x, y));
                }
                OutlineCommand::Close => out.close_path(),
            }
        }
    }
    out
}

/// Where `bytes` live, as a key for a cache that lives no longer than the
/// display list holding them.
pub(crate) fn bytes_key(bytes: &Arc<[u8]>) -> (usize, usize) {
    (Arc::as_ptr(bytes).cast::<u8>() as usize, bytes.len())
}
