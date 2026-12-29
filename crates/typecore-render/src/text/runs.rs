//! A drawn body's lines as display list items: each run's highlight, its
//! glyphs as glyph runs in the faces that shaped them, and its underline
//! and strikethrough, in the order SlideGlance 1's path mode drew them
//! (`segment_as_path_painted`, `emit_pieces`, `bullet_as_path_painted`).

use std::cell::OnceCell;
use std::sync::Arc;

use typecore_color::ResolvedColor;

use typecore_draw::{
    Affine, DisplayList, DrawError, Fill, FillRule, Glyph, GlyphRun, GradientStop, Group, Item,
    Paint, Picture, Point, Rect, Stops,
};
use typecore_font::decoration::DecorationMetrics;
use typecore_font::{FontFace, TextMeasurer};
use typecore_text::EquationFace;
use typecore_text::applied::{ParagraphPaint, RunPaint, TextFill};
use typecore_text::drawn::{
    DrawnBullet, DrawnGlyph, DrawnLine, DrawnPiece, MATH_REFUSED, PieceKind,
};

use super::decoration::{
    LinePaints, decoration_items, decoration_rects, highlight, snap_to_point_grid,
};
use super::faces::Faces;
use super::fill::RunFills;
use super::links::RunLinks;
use super::math::{EquationFont, RunFill, equation};
use super::paint::{UNSTATED, bold_stroke, outline, synthesizes_bold, text_color};
use super::reflection::{RunLine, reflected};
use crate::element_style::TextAt;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::picture_data::PictureData;

/// px per pt at 96 dpi.
pub(super) const PX_PER_PT: f64 = 96.0 / 72.0;

/// The slant a synthesized italic takes, in degrees.
const ITALIC_SLANT_DEGREES: f64 = 12.0;

/// What a body's lines are drawn into and painted with.
pub(crate) struct Painter<'p, 'a> {
    pub list: &'p mut DisplayList,
    pub faces: &'p mut Faces,
    pub paints: &'p [ParagraphPaint<'a>],
    pub measurer: &'p dyn TextMeasurer,
    /// The top of the text block, which decoration lines lie a whole number
    /// of points below.
    pub block_top: f64,
    pub notes: &'p mut Notes,
    /// The face equations are drawn in, parsed the first time one is.
    pub equations: &'p EquationFace<'p>,
    pub equation_font: OnceCell<Option<EquationFont<'p>>>,
    /// What a run's pattern and picture fills resolve through.
    pub fills: RunFills<'p>,
    /// What the runs' links are found through; `None` for text that states none (a chart's).
    pub links: Option<RunLinks<'p>>,
    /// The colour each part of the words is drawn in, made of the one it states; `None` draws
    /// the stated colours.
    pub recolour: Option<&'p dyn Fn(TextAt, ResolvedColor) -> ResolvedColor>,
    /// Which part of the words is being painted, which `recolour` is asked for.
    pub at: TextAt,
    /// Whether the glyph runs keep their characters for the backends that carry them
    /// ([`GlyphRun::text_layer`]): false for a body drawn as shapes (`forceAA`).
    pub text_layer: bool,
}

impl<'a> Painter<'_, 'a> {
    /// The paint of the run `run` of paragraph `paragraph`.
    fn paint(&self, paragraph: usize, run: usize) -> RunPaint<'a> {
        self.paints
            .get(paragraph)
            .and_then(|p| p.runs.get(run))
            .cloned()
            .unwrap_or_default()
    }

    /// The items of `line`: its bullet, then each piece.
    pub(crate) fn line(&mut self, line: &DrawnLine) -> Result<Vec<Item>, RenderError> {
        let mut items = Vec::new();
        if let Some(bullet) = &line.bullet {
            items.extend(self.bullet(line, bullet)?);
        }
        for piece in &line.pieces {
            items.extend(self.piece(line, piece)?);
        }
        Ok(items)
    }

    /// A bullet's glyphs in its own colour, else its text's, or its
    /// picture.
    pub(crate) fn bullet(
        &mut self,
        line: &DrawnLine,
        bullet: &DrawnBullet,
    ) -> Result<Vec<Item>, RenderError> {
        let paragraph = line.paragraph;
        match bullet {
            DrawnBullet::Text {
                text,
                size_pt,
                baseline,
                glyphs,
                follows,
            } => {
                // A bullet stating its own colour keeps it; one stating none
                // takes its run's fill, a gradient laid over the line among
                // them, as PowerPoint 16.113 for Mac paints it.
                let own = self.paints.get(paragraph).and_then(|p| p.bullet);
                let fill = match (own, follows) {
                    (Some(color), _) => Some(Paint::Solid(color)),
                    (None, Some(run)) => {
                        let paint = self.paint(paragraph, *run);
                        self.text_paint(&paint, line)?
                    }
                    (None, None) => Some(Paint::Solid(UNSTATED)),
                };
                let Some(fill) = fill else {
                    return Ok(Vec::new());
                };
                let x = glyphs.first().map_or(0.0, |g| g.x);
                let runs = self.glyph_runs(text, glyphs, (x, *baseline), size_pt * PX_PER_PT)?;
                Ok(runs
                    .into_iter()
                    .map(|(run, _)| {
                        let mut run = run;
                        run.fill = Some(Fill {
                            paint: fill.clone(),
                            rule: FillRule::NonZero,
                        });
                        Item::Glyphs(run)
                    })
                    .collect())
            }
            DrawnBullet::Picture {
                x,
                baseline,
                side,
                bytes,
                ..
            } => {
                let data = match &self.fills.paints {
                    Some(paints) => paints.pictures.raster(bytes),
                    None => PictureData::read_shared(bytes),
                };
                let Some(data) = data else {
                    return Ok(Vec::new());
                };
                let Some(image) = self.list.add_image(data.image) else {
                    return Ok(Vec::new());
                };
                let picture =
                    Picture::new(image, Rect::new(*x, baseline - side, *side, *side), None)?;
                Ok(vec![Item::Picture(picture)])
            }
        }
    }

    /// One piece: its highlight, its glyphs, its lines, each with the run's effects of its own.
    ///
    /// PowerPoint 16.114 laid the shadow, the glow and the reflection of a run's letters over its
    /// highlight, and those of the line under them over the letters
    /// (`testing/powerpoint-probes/reflections`, `reflections-away`).
    pub(crate) fn piece(
        &mut self,
        line: &DrawnLine,
        piece: &DrawnPiece,
    ) -> Result<Vec<Item>, RenderError> {
        let paint = self.paint(line.paragraph, piece.run);
        if piece.kind == PieceKind::Equation {
            return self.equation(line, piece, &paint);
        }
        let mut behind = Vec::new();
        if let Some(color) = paint.highlight {
            let size_px = piece.size_pt * PX_PER_PT;
            let (top, band) = match line.highlight_band {
                Some(band) => (line.baseline, band),
                // No line measured: 0.85 of the size above the baseline and
                // 0.25 below it.
                None => (piece.baseline, (size_px * 0.85, size_px * 0.25)),
            };
            behind.extend(highlight((piece.x, top, piece.width), band, color)?);
        }
        let mut letters = Vec::new();
        let text_paint = self.text_paint(&paint, line)?;
        let stroke = outline(&paint)?;
        let (link, hover) = self.links.map(|l| l.of(&paint)).unwrap_or_default();
        let size_px = piece.size_pt * PX_PER_PT;
        for (run, face) in self.glyph_runs(
            &piece.text,
            &piece.glyphs,
            (piece.x, piece.baseline),
            size_px,
        )? {
            let fill = text_paint.clone().map(|paint| Fill {
                paint,
                rule: FillRule::NonZero,
            });
            let bold = stroke.is_none()
                && piece.props.bold.unwrap_or(false)
                && synthesizes_bold(true, &face);
            let mut drawn = Vec::new();
            if bold && let Some(fill) = &fill {
                let mut under = run.clone();
                under.stroke = Some(bold_stroke(fill.paint.clone(), size_px)?);
                drawn.push(Item::Glyphs(under));
            }
            let mut over = run;
            over.fill = fill;
            over.stroke = stroke.clone();
            // The glyphs a synthesized bold draws under these carry none: one link, one area.
            over.link = link.clone();
            over.hover = hover.clone();
            if over.fill.is_some() || over.stroke.is_some() {
                drawn.push(Item::Glyphs(over));
            }
            // A face that does not slant on its own is slanted 12 degrees
            // about the baseline; a glyph standing upright is not.
            if piece.kind == PieceKind::Text
                && piece.props.italic.unwrap_or(false)
                && !face.draws_italic()
            {
                let mut group = Group::new(drawn);
                let slant = libm::tan(ITALIC_SLANT_DEGREES.to_radians());
                group.transform = Affine::translate(slant * piece.baseline, 0.0)
                    .then(Affine::skew_x(-ITALIC_SLANT_DEGREES));
                letters.push(Item::Group(group));
            } else {
                letters.extend(drawn);
            }
        }
        let decorated = piece.props.underline.is_some_and(|u| u.is_drawn())
            || piece.props.strike.is_some_and(|s| s.is_drawn());
        let mut lines = Vec::new();
        if decorated {
            let metrics = piece.glyphs.first().map_or_else(
                || {
                    self.measurer.decoration_metrics(
                        piece.props.font_family.as_deref(),
                        piece.props.font_family_ea.as_deref(),
                    )
                },
                |g| DecorationMetrics::of_face(&g.face),
            );
            let text = text_paint.clone().unwrap_or(Paint::Solid(UNSTATED));
            let mut rects = decoration_rects(
                (piece.x, piece.baseline, piece.width),
                size_px,
                &piece.props,
                &metrics,
                &LinePaints {
                    text,
                    underline: super::paint::underline_color(&paint),
                },
            );
            snap_to_point_grid(&mut rects, self.block_top);
            lines = decoration_items(rects)?;
        }
        let mut items = Vec::new();
        for part in [behind, letters, lines] {
            items.extend(Self::lit(part, &paint, line, piece)?);
        }
        Ok(items)
    }

    /// `part` of what `piece` draws, with the effects its run states round it.
    fn lit(
        part: Vec<Item>,
        paint: &RunPaint<'_>,
        line: &DrawnLine,
        piece: &DrawnPiece,
    ) -> Result<Vec<Item>, RenderError> {
        match &paint.effects {
            Some(effects) => {
                let size_px = piece.size_pt * PX_PER_PT;
                // The glyphs lie within the run's advance and a generous em
                // above and below the line's baseline.
                let cell = Rect::new(
                    piece.x,
                    line.baseline - 1.5 * size_px,
                    piece.width.max(0.0),
                    2.0 * size_px,
                );
                let drawn = super::effects::around(part, effects, piece.size_pt, cell)?;
                match effects.reflection {
                    Some(stated) => reflected(drawn, stated, RunLine::of(line, piece)),
                    None => Ok(drawn),
                }
            }
            None => Ok(part),
        }
    }

    /// An equation in the run's paint, with no highlight, lines or effects,
    /// as SlideGlance 1's path mode drew one. A run stating no fill paints
    /// its equation's uncoloured parts with nothing, as it paints its text.
    fn equation(
        &mut self,
        line: &DrawnLine,
        piece: &DrawnPiece,
        paint: &RunPaint<'_>,
    ) -> Result<Vec<Item>, RenderError> {
        let alpha = match (&paint.fill, text_color(paint)) {
            (
                Some(
                    TextFill::Gradient { .. }
                    | TextFill::Pattern { .. }
                    | TextFill::Picture { .. },
                ),
                _,
            )
            | (_, None) => 1.0,
            (_, Some(color)) => color.alpha,
        };
        let paint = self.text_paint(paint, line)?;
        let equations = self.equations;
        let Some(font) = self
            .equation_font
            .get_or_init(|| EquationFont::of(equations.source()))
        else {
            self.notes.push(MATH_REFUSED);
            return Ok(Vec::new());
        };
        let Some(paint) = paint else {
            return Ok(Vec::new());
        };
        Ok(equation(
            piece,
            font,
            &RunFill { paint, alpha },
            (self.list, self.faces, self.notes),
        )?)
    }

    /// `glyphs` (of a piece drawing `text`) as glyph runs from `origin`, one
    /// per stretch drawn in one face, each with the characters its
    /// clusters cover and the face that draws it.
    fn glyph_runs(
        &mut self,
        text: &str,
        glyphs: &[DrawnGlyph],
        origin: (f64, f64),
        size_px: f64,
    ) -> Result<Vec<(GlyphRun, Arc<FontFace>)>, DrawError> {
        let chars: Vec<char> = text.chars().collect();
        let mut starts: Vec<usize> = glyphs.iter().map(|g| g.cluster).collect();
        starts.sort_unstable();
        starts.dedup();
        // Where the cluster starting at `c` ends: the next cluster's start.
        let cluster_end = |c: usize| {
            starts
                .iter()
                .find(|&&s| s > c)
                .copied()
                .unwrap_or(chars.len())
        };
        let mut out = Vec::new();
        let mut at = 0;
        while at < glyphs.len() {
            let face = &glyphs[at].face;
            let mut end = at + 1;
            while end < glyphs.len() && glyphs[end].face.same_face(face) {
                end += 1;
            }
            let stretch = &glyphs[at..end];
            at = end;
            if size_px <= 0.0 {
                continue;
            }
            let first = stretch.iter().map(|g| g.cluster).min().unwrap_or(0);
            let last = stretch.iter().map(|g| g.cluster).max().unwrap_or(0);
            let upto = cluster_end(last).min(chars.len());
            let Some(id) = self.faces.id_of(self.list, face) else {
                continue;
            };
            let run_text: String = chars.get(first..upto).unwrap_or_default().iter().collect();
            let run_glyphs: Vec<Glyph> = stretch
                .iter()
                .map(|g| Glyph {
                    id: g.id,
                    cluster: g.cluster - first,
                    x: g.x - origin.0,
                    y: g.y - origin.1,
                    advance: g.advance,
                    rotate: g.rotate,
                })
                .collect();
            let mut run = GlyphRun::new(
                id,
                size_px,
                Point::new(origin.0, origin.1),
                run_text,
                run_glyphs,
            )?;
            run.text_layer = self.text_layer;
            out.push((run, Arc::clone(face)));
        }
        Ok(out)
    }
}

impl Painter<'_, '_> {
    /// What a run's glyphs and its text-coloured lines are painted with: its
    /// gradient, pattern or picture laid over `line` where it states one that
    /// paints, else its colour.
    fn text_paint(
        &mut self,
        paint: &RunPaint<'_>,
        line: &DrawnLine,
    ) -> Result<Option<Paint>, RenderError> {
        if let Some(fill) = &paint.fill
            && let Some(over) = self.fills.on_line(fill, line, self.list, self.notes)?
        {
            return Ok(Some(self.recoloured(over)));
        }
        Ok(text_color(paint).map(|c| self.recoloured(Paint::Solid(c))))
    }

    /// `paint` in the colours [`Painter::recolour`] makes of its own: a gradient's every stop,
    /// a pattern drawn as stated.
    fn recoloured(&self, paint: Paint) -> Paint {
        let Some(recolour) = self.recolour else {
            return paint;
        };
        let at = self.at;
        let stops = |stops: &Stops| {
            Stops::new(
                stops
                    .as_slice()
                    .iter()
                    .map(|s| GradientStop {
                        offset: s.offset,
                        color: recolour(at, s.color),
                    })
                    .collect(),
            )
            .unwrap_or_else(|_| stops.clone())
        };
        match paint {
            Paint::Solid(c) => Paint::Solid(recolour(at, c)),
            Paint::Linear(mut g) => {
                g.stops = stops(&g.stops);
                Paint::Linear(g)
            }
            Paint::Radial(mut g) => {
                g.stops = stops(&g.stops);
                Paint::Radial(g)
            }
            other @ Paint::Pattern(_) => other,
        }
    }
}
