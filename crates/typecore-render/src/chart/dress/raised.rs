//! A shape of a chart in the scene its dress gives it: lit as the drawing's own shapes are, with a bevel
//! along its edge.
//!
//! PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `modelled`, `moulded` and `glazed`)
//! lit columns, slices and bubbles by every rig, direction, material and bevel as it lights shapes, the
//! solid ending at the outer side of the border and the border drawn whole and single; and it turned the
//! bars of a series, where their points do not vary, as one solid about the middle of the box round them.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Clip, DrawError, EdgeMode, FillRule, ImageFormat, Item, Path};

use super::Dress;
use super::drawn::{Figure, Shape};
use crate::chart::common::effects::moved;
use crate::chart::context::Chart;
use crate::chart::scale::Rect;
use crate::error::RenderError;
use crate::spec::fill::RelRect;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, GradientSpec, OutlineSpec, PatternSpec};
use crate::three_d::coats::{Coat, Cover, coated};
use crate::three_d::{Line, Outline, Solids, ThreeD, lit_in, whole};

/// The colour a picture is taken for on a bevel where its own mean is not to be had.
const UNREAD_TONE: Rgb = Rgb::new(0x80, 0x80, 0x80);

/// `color` without its transparency.
fn opaque(color: ResolvedColor) -> ResolvedColor {
    ResolvedColor::opaque(color.rgb)
}

/// The colour halfway between the two of `pattern`.
fn between(pattern: &PatternSpec) -> ResolvedColor {
    let (a, b) = (pattern.foreground.rgb, pattern.background.rgb);
    let halfway = |a: u8, b: u8| u8::midpoint(a, b);
    let halfway = Rgb::new(halfway(a.r, b.r), halfway(a.g, b.g), halfway(a.b, b.b));
    ResolvedColor::opaque(halfway)
}

/// `gradient` without its transparency, and how opaque it is where it is so alike all over.
fn opaque_gradient(mut gradient: GradientSpec) -> (GradientSpec, Option<f64>) {
    let first = gradient.stops.first().map_or(1.0, |stop| stop.color.alpha);
    let even = gradient.stops.iter().all(|stop| stop.color.alpha == first);
    for stop in &mut gradient.stops {
        stop.color = opaque(stop.color);
    }
    (gradient, even.then_some(first))
}

/// `pattern` without its transparency, and how opaque it is where it is so alike all over.
fn opaque_pattern(mut pattern: PatternSpec) -> (PatternSpec, Option<f64>) {
    let (front, back) = (pattern.foreground.alpha, pattern.background.alpha);
    pattern.foreground = opaque(pattern.foreground);
    pattern.background = opaque(pattern.background);
    (pattern, (front == back).then_some(front))
}

/// `fill` without its transparency, and how opaque it is where it is so alike all over. A picture is left as
/// it is, and is opaque where its format has no transparent pixels and it covers its box.
fn opaque_fill(fill: &FillSpec) -> (FillSpec, Option<f64>) {
    match fill {
        FillSpec::None => (FillSpec::None, Some(1.0)),
        FillSpec::Solid(color) => (FillSpec::Solid(opaque(*color)), Some(color.alpha)),
        FillSpec::Gradient(gradient) => {
            let (gradient, alpha) = opaque_gradient(gradient.clone());
            (FillSpec::Gradient(gradient), alpha)
        }
        FillSpec::Pattern(pattern) => {
            let (pattern, alpha) = opaque_pattern(pattern.clone());
            (FillSpec::Pattern(pattern), alpha)
        }
        FillSpec::Picture(picture) => {
            let whole = matches!(picture.data.image.format, ImageFormat::Jpeg)
                && picture.alpha >= 1.0
                && picture.effects.is_none()
                && picture.src_rect.is_none()
                && picture.stretch.is_none_or(|by| by == RelRect::default());
            (fill.clone(), whole.then_some(1.0))
        }
    }
}

/// `line` without its transparency, and how opaque it is where it is so alike all over.
fn opaque_line(line: OutlineSpec) -> (OutlineSpec, Option<f64>) {
    let (fill, alpha) = match line.fill {
        LineFill::Solid(color) => (LineFill::Solid(opaque(color)), Some(color.alpha)),
        LineFill::Gradient(gradient) => {
            let (gradient, alpha) = opaque_gradient(gradient);
            (LineFill::Gradient(gradient), alpha)
        }
        LineFill::Pattern(pattern) => {
            let (pattern, alpha) = opaque_pattern(pattern);
            (LineFill::Pattern(pattern), alpha)
        }
    };
    (OutlineSpec { fill, ..line }, alpha)
}

impl Chart<'_, '_> {
    /// `shape` in `dress`, whose fill is not `a:noFill`, lit and raised in the scene `relief`.
    pub(super) fn raised(
        &self,
        relief: &ThreeD,
        dress: &Dress,
        shape: &Shape,
    ) -> Result<Vec<Item>, RenderError> {
        let Rect { x, y, w, h } = shape.among.unwrap_or_else(|| shape.figure.bounds());
        if relief.looks_straight(w, h) {
            return self.raised_straight(relief, dress, shape);
        }
        // The scene turns what it shows about the middle of a box that begins at the origin.
        let figure = shape.figure.moved(-x, -y);
        let dress = Dress {
            border: dress.border.as_ref().map(|border| whole(border, false)),
            ..dress.clone()
        };
        let copies = shape.copies.clone();
        let copies = copies.map(|copies| vec![moved(copies, -x, -y)]);
        let over = shape.among.map(|_| Rect::new(0.0, 0.0, w, h));
        let face = self.face(&dress, (x, y), &figure, copies, over)?;
        let Rect {
            w: wide, h: high, ..
        } = shape.figure.bounds();
        let raised = self.solid(&dress, &figure, |outline, solids| {
            let outline = Outline {
                widest: Some(wide.min(high) / 2.0 + outline.line.map_or(0.0, |line| line.outside)),
                width: w,
                height: h,
                ..outline
            };
            lit_in(relief, &outline, face, solids)
        })?;
        Ok(vec![moved(raised, x, y)])
    }

    /// [`Self::raised`] in a scene that looks straight at the shape: its fill and its border each lit as it
    /// is painted.
    fn raised_straight(
        &self,
        relief: &ThreeD,
        dress: &Dress,
        shape: &Shape,
    ) -> Result<Vec<Item>, RenderError> {
        let (at, figure) = ((0.0, 0.0), &shape.figure);
        let (fill, alpha) = opaque_fill(&dress.fill);
        let of_fill = |fill: FillSpec| -> Result<Vec<Item>, RenderError> {
            match &shape.copies {
                Some(copies) => Ok(copies.clone()),
                None => self.body(
                    &Dress {
                        fill,
                        ..dress.clone()
                    },
                    at,
                    figure,
                ),
            }
        };
        let cover = match alpha {
            Some(alpha) => Cover::Even(alpha),
            None => Cover::As(of_fill(dress.fill.clone())?),
        };
        let mut coats = vec![Coat {
            about: self.tone(&fill),
            items: of_fill(fill)?,
            from: 0.0,
            to: f64::INFINITY,
            cover,
        }];
        if let Some(border) = &dress.border {
            let (line, alpha) = opaque_line(whole(border, false));
            let of_line = |line: OutlineSpec| {
                let border = Some(line);
                let dress = Dress {
                    border,
                    ..dress.clone()
                };
                self.border_of(&dress, at, figure, shape.among)
            };
            let cover = match alpha {
                Some(alpha) => Cover::Even(alpha),
                None => Cover::As(of_line(whole(border, false))?),
            };
            let (_, edged) = figure.edge(border)?;
            let (width, outside) = (edged.width, edged.outside(1.0));
            // A clear border shows the fill that runs on below it, to the edge of the shape.
            let clear = !matches!(cover, Cover::Even(cover) if cover >= 1.0);
            coats[0].from = if clear { outside } else { width };
            coats.push(Coat {
                about: match &line.fill {
                    LineFill::Pattern(pattern) => between(pattern),
                    LineFill::Solid(_) | LineFill::Gradient(_) => {
                        ResolvedColor::opaque(UNREAD_TONE)
                    }
                },
                items: of_line(line)?,
                from: 0.0,
                to: width,
                cover,
            });
        }
        self.solid(dress, figure, |outline, solids| {
            coated(relief, &outline, coats, solids)
        })
    }

    /// The colour `fill` is on the whole, where it has more than one about each point.
    fn tone(&self, fill: &FillSpec) -> ResolvedColor {
        let tone = match fill {
            FillSpec::Pattern(pattern) => Some(between(pattern)),
            FillSpec::Picture(picture) => self.env.pictures.mean(&picture.data.image),
            FillSpec::None | FillSpec::Solid(_) | FillSpec::Gradient(_) => None,
        };
        tone.unwrap_or(ResolvedColor::opaque(UNREAD_TONE))
    }

    /// What `draw` gives of the outline of `figure` in `dress` as a solid is raised over it.
    fn solid(
        &self,
        dress: &Dress,
        figure: &Figure,
        draw: impl FnOnce(Outline<'_>, &mut Solids<'_>) -> Result<Vec<Item>, DrawError>,
    ) -> Result<Vec<Item>, RenderError> {
        let (edge, line) = match &dress.border {
            Some(border) => {
                let (edge, line) = figure.edge(border)?;
                (edge, Line::of(&line, 1.0, true))
            }
            None => (figure.path()?, None),
        };
        let clip = Clip {
            path: edge.clone(),
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        };
        let paths: [&Path; 1] = [&edge];
        let Rect { w, h, .. } = figure.bounds();
        let outline = Outline {
            paths: &paths,
            strokes: &paths,
            clip: &clip,
            fill: &dress.fill,
            line,
            widest: None,
            width: w,
            height: h,
        };
        let mut sink = self.env.sink.borrow_mut();
        let sink = &mut *sink;
        let mut solids = Solids {
            work: sink.solids,
            notes: &mut sink.notes,
        };
        Ok(draw(outline, &mut solids)?)
    }
}

#[cfg(test)]
mod tests;
