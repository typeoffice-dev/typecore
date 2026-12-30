//! A flat drawing lit by a camera that looks straight at it: its face in the light of the rig, and along its
//! outline the strips of the bevel, each showing what the drawing shows there.
//!
//! PowerPoint 16.114 for Mac ran the gradient, the pattern and the picture of a column, a slice and an area
//! on through the bevel, lit by its slope, and a translucent fill was as translucent there as on the face,
//! an opaque border over it as opaque (`testing/powerpoint-probes/chart-styles`, `glazed`).

use std::collections::BTreeMap;
use std::mem;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, DrawError, Fill, FillRule, GradientStop, Group, Item, LinearGradient, Mask,
    MaskKind, Opacity, Paint, PathBuilder, PathItem, Point, RadialGradient, Shade, Spread, Stops,
    Stroke,
};

use super::bevel::{SEAM, inset_of, opaque};
use super::body::facing;
use super::budget::{self, Solids};
use super::contour::contour_of;
use super::outline::{Cut, Outline};
use super::relief::{Relief, facing_degrees};
use super::scene::Stage;
use super::slope::colour_at;
use super::spec::ThreeD;
use super::surface::lit;
use crate::polygons::Polygon;

/// The most the colour of a coat changes along a strip that is painted in the colours of its middle, in
/// levels of a channel.
const EVEN: f64 = 4.0;

/// How far the colour of a coat changes along one piece of a strip that is lighter than the face, in levels
/// of a channel, and the most pieces a strip is cut into for it.
const STEP: f64 = 16.0;
const MOST_PIECES: f64 = 16.0;

/// One coat of a flat drawing: its fill, or the line round it.
pub(crate) struct Coat {
    /// What it draws, opaque.
    pub items: Vec<Item>,
    /// Where it begins and ends on the bevel, px in from the outline of the solid.
    pub from: f64,
    pub to: f64,
    /// The colour, on the whole, of a coat that has more than one about each point: a pattern, a picture.
    pub about: ResolvedColor,
    pub cover: Cover,
}

/// How much of what lies behind it a coat covers.
pub(crate) enum Cover {
    /// As much at every point, from 0 to 1.
    Even(f64),
    /// As much as these items do.
    As(Vec<Item>),
}

impl Coat {
    fn hides_all(&self) -> bool {
        matches!(self.cover, Cover::Even(cover) if cover >= 1.0)
    }
}

/// `coats`, the lowest first, on the solid `three_d` raises over `outline`, in a scene that looks straight at
/// it ([`ThreeD::looks_straight`]); lit but flat where its planes are more than `solids` has left.
pub(crate) fn coated(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    coats: Vec<Coat>,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, DrawError> {
    let stage = Stage::of(three_d, outline.width, outline.height);
    let face = stage.face_shade();
    let bevel = three_d.shape.bevel_top.as_ref();
    let cut = Cut::of(three_d, outline, bevel.is_some(), false, solids)?
        .filter(|cut| solids.take(budget::flat(cut)));
    let Some(cut) = cut else {
        return on_layers(coats, |coats| lit(drawn_by(coats), Some(face)));
    };
    let contour = contour_of(three_d, outline, &cut)?;
    let relief = bevel.map(|bevel| stage.relief(bevel, outline, false, stage.plane));
    let Some(relief) = relief.filter(|relief| relief.width() > 0.0) else {
        let mut out = on_layers(coats, |coats| lit(drawn_by(coats), Some(face)))?;
        out.extend(contour);
        return Ok(out);
    };
    let band = Band {
        polygons: &cut.fine,
        clip: outline.solid_clip(&cut.fine)?,
        relief,
        face,
    };
    // The bevel lies over the half of the contour within the solid.
    let mut out = contour;
    out.extend(on_layers(coats, |coats| {
        let strips = band.strips(coats)?;
        let mut items = lit(drawn_by(coats), Some(face))?;
        if !strips.is_empty() {
            let mut group = Group::new(strips);
            group.clip = Some(band.clip.clone());
            items.push(Item::Group(group));
        }
        Ok(items)
    })?);
    Ok(out)
}

/// What `coats` draw, taken from them.
fn drawn_by(coats: &mut [Coat]) -> Vec<Item> {
    coats
        .iter_mut()
        .flat_map(|coat| mem::take(&mut coat.items))
        .collect()
}

/// What `draw` gives for `coats`: for all of them as one where each hides what lies behind it, else for one
/// after the other, as clear as it is.
fn on_layers(
    mut coats: Vec<Coat>,
    draw: impl Fn(&mut [Coat]) -> Result<Vec<Item>, DrawError>,
) -> Result<Vec<Item>, DrawError> {
    if coats.iter().all(Coat::hides_all) {
        return draw(&mut coats);
    }
    let mut out = Vec::new();
    for mut coat in coats {
        let items = draw(std::slice::from_mut(&mut coat))?;
        let mut group = Group::new(items);
        match coat.cover {
            Cover::Even(cover) => group.opacity = Opacity::new(cover)?,
            Cover::As(items) => {
                let kind = MaskKind::Alpha;
                group.mask = Some(Box::new(Mask { kind, items }));
            }
        }
        out.push(Item::Group(group));
    }
    Ok(out)
}

/// The bevel of a solid seen straight on.
struct Band<'a> {
    polygons: &'a [Polygon],
    /// The area of the solid's front.
    clip: Clip,
    relief: Relief<'a>,
    /// The light on the face.
    face: Shade,
}

impl Band<'_> {
    /// What `coats` show on the bevel.
    fn strips(&self, coats: &[Coat]) -> Result<Vec<Item>, DrawError> {
        let width = self.relief.width();
        let coats: Vec<Shown<'_>> = coats
            .iter()
            .map(|coat| Shown {
                from: (coat.from / width).clamp(0.0, 1.0),
                to: (coat.to / width).clamp(0.0, 1.0),
                paint: paint_of(&coat.items).filter(|paint| !matches!(paint, Paint::Pattern(_))),
                about: coat.about,
            })
            .filter(|coat| coat.to - coat.from > 1e-6)
            .collect();
        let mut lights: BTreeMap<i32, Vec<(f64, Shade)>> = BTreeMap::new();
        let mut out = Vec::new();
        for (index, poly) in self.polygons.iter().enumerate() {
            let (outward, inset) = inset_of(poly, facing(self.polygons, index), width);
            for (i, &normal) in outward.iter().enumerate() {
                let next = (i + 1) % poly.len();
                let key = facing_degrees(normal);
                let across = lights.entry(key).or_insert_with(|| {
                    let angle = f64::from(key).to_radians();
                    self.relief.across((libm::cos(angle), libm::sin(angle)))
                });
                let strip = Strip {
                    edge: (poly[i], poly[next]),
                    inner: (inset[i], inset[next]),
                    outward: normal,
                    width,
                    across,
                    face: self.face,
                };
                strip.drawn(&coats, &mut out)?;
            }
        }
        Ok(out)
    }
}

/// The point `f` of the way from `a` to `b`.
fn lerp(a: (f64, f64), b: (f64, f64), f: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

/// A coat as the bevel shows it.
struct Shown<'a> {
    /// The part of the bevel it covers, from 0 at the outline to 1 at its inner side.
    from: f64,
    to: f64,
    /// What it is painted in, where that tells its colour at every point.
    paint: Option<&'a Paint>,
    about: ResolvedColor,
}

impl Shown<'_> {
    fn colour(&self, at: (f64, f64)) -> ResolvedColor {
        let told = self.paint.and_then(|paint| colour_of(paint, at));
        opaque(told.unwrap_or(self.about))
    }
}

/// The strip of a bevel along one edge of its outline.
struct Strip<'a> {
    edge: ((f64, f64), (f64, f64)),
    /// Where the edge lies at the inner side of the bevel.
    inner: ((f64, f64), (f64, f64)),
    outward: (f64, f64),
    width: f64,
    /// The light across it.
    across: &'a [(f64, Shade)],
    face: Shade,
}

impl Strip<'_> {
    /// Draws what `coats` show on the strip. A coat of hardly more than one colour along it is painted in
    /// that, lit, and neighbours of that kind as one; another shows through a veil that takes the light of
    /// the face to that of the strip.
    fn drawn(&self, coats: &[Shown<'_>], out: &mut Vec<Item>) -> Result<(), DrawError> {
        let mut painted: Option<(f64, f64, Vec<GradientStop>)> = None;
        for coat in coats {
            let change = self.change(coat);
            if coat.paint.is_none() || change > EVEN {
                self.painted(painted.take(), out)?;
                self.veiled(coat, change, out)?;
                continue;
            }
            let lit = self.places(coat).into_iter().map(|(offset, shade)| {
                let color = shade.apply(coat.colour(self.at(offset, 0.5)));
                GradientStop { offset, color }
            });
            match &mut painted {
                Some((_, to, stops)) if (*to - coat.from).abs() < 1e-6 => {
                    *to = coat.to;
                    stops.extend(lit);
                }
                _ => {
                    self.painted(painted.take(), out)?;
                    painted = Some((coat.from, coat.to, lit.collect()));
                }
            }
        }
        self.painted(painted, out)
    }

    /// The point `across` the strip, from 0 at the outline to 1 at its inner side, and `along` it, from 0 to 1.
    fn at(&self, across: f64, along: f64) -> (f64, f64) {
        let from = lerp(self.edge.0, self.inner.0, across);
        lerp(from, lerp(self.edge.1, self.inner.1, across), along)
    }

    /// How far the colour of `coat` changes along the strip, in levels of the channel it changes most in.
    fn change(&self, coat: &Shown<'_>) -> f64 {
        if matches!(coat.paint, None | Some(Paint::Solid(_))) {
            return 0.0;
        }
        let along = |across: f64| {
            let [a, b, c] = [0.0, 0.5, 1.0].map(|along| {
                let Rgb { r, g, b } = coat.colour(self.at(across, along)).rgb;
                [r, g, b]
            });
            (0..3)
                .map(|k| a[k].max(b[k]).max(c[k]) - a[k].min(b[k]).min(c[k]))
                .max()
        };
        let most = along(coat.from).max(along(coat.to));
        f64::from(most.unwrap_or(0))
    }

    /// The light across the part of the strip that `coat` covers, from its one side to the other.
    fn places(&self, coat: &Shown<'_>) -> Vec<(f64, Shade)> {
        let within = |(at, _): &&(f64, Shade)| *at > coat.from && *at < coat.to;
        let mut places = vec![(coat.from, self.light(coat.from))];
        places.extend(self.across.iter().filter(within).copied());
        places.push((coat.to, self.light(coat.to)));
        places
    }

    /// The light at `across`, between the sampled places next to it.
    fn light(&self, across: f64) -> Shade {
        let after = self.across.partition_point(|(at, _)| *at <= across);
        let below = &self.across[after.saturating_sub(1)];
        let above = &self.across[after.min(self.across.len() - 1)];
        let run = above.0 - below.0;
        if run <= f64::EPSILON || across <= below.0 {
            return below.1;
        }
        let share = ((across - below.0) / run).clamp(0.0, 1.0);
        let between = |a: f64, b: f64| a + (b - a) * share;
        let (a, b) = (below.1, above.1);
        Shade {
            gain: [0, 1, 2].map(|k| between(a.gain[k], b.gain[k])),
            added: [0, 1, 2].map(|k| between(a.added[k], b.added[k])),
            alpha: between(a.alpha, b.alpha),
        }
    }

    /// The part of the strip `across` it and `along` it in `stops`, which run across the whole of it.
    fn part(
        &self,
        across: (f64, f64),
        along: (f64, f64),
        stops: Vec<GradientStop>,
    ) -> Result<PathItem, DrawError> {
        let corners = [
            self.at(across.0, along.0),
            self.at(across.0, along.1),
            self.at(across.1, along.1),
            self.at(across.1, along.0),
        ];
        let mut path = PathBuilder::new();
        path.move_to(corners[0].0, corners[0].1);
        for corner in &corners[1..] {
            path.line_to(corner.0, corner.1);
        }
        path.close();
        let start = lerp(self.edge.0, self.edge.1, 0.5);
        let (across_x, across_y) = (self.outward.0 * self.width, self.outward.1 * self.width);
        let paint = Paint::Linear(Box::new(LinearGradient {
            start: Point::new(start.0, start.1),
            end: Point::new(start.0 - across_x, start.1 - across_y),
            stops: Stops::new(stops)?,
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        }));
        let rule = FillRule::NonZero;
        Ok(PathItem::filled(path.finish()?, Fill { paint, rule }))
    }

    /// Draws the part of the strip from one place to another in the stops of its own colours.
    fn painted(
        &self,
        part: Option<(f64, f64, Vec<GradientStop>)>,
        out: &mut Vec<Item>,
    ) -> Result<(), DrawError> {
        let Some((from, to, stops)) = part else {
            return Ok(());
        };
        let mut item = self.part((from, to), (0.0, 1.0), stops)?;
        let paint = item.fill.as_ref().map(|fill| fill.paint.clone());
        item.stroke = paint.map(|paint| Stroke::new(paint, SEAM)).transpose()?;
        out.push(Item::Path(item));
        Ok(())
    }

    /// Draws the veil over `coat`, whose colour changes by `change` levels along the strip.
    fn veiled(&self, coat: &Shown<'_>, change: f64, out: &mut Vec<Item>) -> Result<(), DrawError> {
        let places = self.places(coat);
        let lightens = |(at, shade): &(f64, Shade)| {
            let colour = coat.colour(self.at(*at, 0.5));
            let (seen, wanted) = (self.face.apply(colour).rgb, shade.apply(colour).rgb);
            wanted.r > seen.r || wanted.g > seen.g || wanted.b > seen.b
        };
        // A veil that darkens does so for every colour, one that lightens for the colour it is made for.
        let pieces = if places.iter().any(lightens) {
            (change / STEP).ceil().clamp(1.0, MOST_PIECES)
        } else {
            1.0
        };
        for piece in 0..pieces as u32 {
            let along = (f64::from(piece) / pieces, f64::from(piece + 1) / pieces);
            let middle = f64::midpoint(along.0, along.1);
            let veils = places.iter().map(|(offset, shade)| {
                let colour = coat.colour(self.at(*offset, middle));
                let veil = if coat.paint.is_some() {
                    veil
                } else {
                    veil_over_many
                };
                GradientStop {
                    offset: *offset,
                    color: veil(&self.face, shade, colour),
                }
            });
            let mut stops: Vec<GradientStop> = veils.collect();
            if stops.iter().all(|stop| stop.color.alpha <= 0.0) {
                continue;
            }
            tint_clear(&mut stops);
            let part = self.part((coat.from, coat.to), along, stops)?;
            out.push(Item::Path(part));
        }
        Ok(())
    }
}

/// The channels of `colour` in the light `shade`.
fn channels(shade: &Shade, colour: ResolvedColor) -> [f64; 3] {
    let Rgb { r, g, b } = colour.rgb;
    let colour = [r, g, b].map(f64::from);
    [0, 1, 2].map(|k| {
        colour[k]
            .mul_add(shade.gain[k], shade.added[k])
            .clamp(0.0, 255.0)
    })
}

/// [`veil`] over a drawing of many colours that is `colour` on the whole, which goes on to show through it:
/// one that lightens is white, and as opaque as brings that colour nearest to what it is in the light `to`.
fn veil_over_many(from: &Shade, to: &Shade, colour: ResolvedColor) -> ResolvedColor {
    let (seen, wanted) = (channels(from, colour), channels(to, colour));
    let up_to_white = seen.map(|seen| 255.0 - seen);
    let gained: f64 = (0..3).map(|k| (wanted[k] - seen[k]) * up_to_white[k]).sum();
    let most: f64 = up_to_white.iter().map(|room| room * room).sum();
    if gained <= 0.0 || most <= 0.0 {
        return veil(from, to, colour);
    }
    ResolvedColor::new(Rgb::new(255, 255, 255), (gained / most).min(1.0))
}

/// What, laid over `colour` in the light `from`, shows it in the light `to`. Over any other colour it shows
/// that in the light `to` as well where that light takes away from the first alike in every channel.
fn veil(from: &Shade, to: &Shade, colour: ResolvedColor) -> ResolvedColor {
    let (before, after) = (channels(from, colour), channels(to, colour));
    let alpha = (0..3)
        .map(|k| {
            let (seen, wanted) = (before[k], after[k]);
            let turned = if from.gain[k] > 0.0 {
                1.0 - to.gain[k] / from.gain[k]
            } else {
                0.0
            };
            let least = if wanted < seen {
                (seen - wanted) / seen
            } else if wanted > seen {
                (wanted - seen) / (255.0 - seen)
            } else {
                0.0
            };
            turned.max(least)
        })
        .fold(0.0, f64::max)
        .clamp(0.0, 1.0);
    let channel = |k: usize| {
        if alpha <= 0.0 {
            return 0;
        }
        let through = (1.0 - alpha) * before[k];
        ((after[k] - through) / alpha).round().clamp(0.0, 255.0) as u8
    };
    ResolvedColor::new(Rgb::new(channel(0), channel(1), channel(2)), alpha)
}

/// Gives the clear ones of `stops` the colour of a neighbour, so that a veil fades out in its own colour.
fn tint_clear(stops: &mut [GradientStop]) {
    let mut last = stops.iter().find(|stop| stop.color.alpha > 0.0).copied();
    for stop in stops {
        match last {
            Some(seen) if stop.color.alpha <= 0.0 => stop.color.rgb = seen.color.rgb,
            _ => last = Some(*stop),
        }
    }
}

/// What `items` are painted in, where they are one path.
fn paint_of(items: &[Item]) -> Option<&Paint> {
    let [item] = items else {
        return None;
    };
    match item {
        Item::Path(path) => {
            let fill = path.fill.as_ref().map(|fill| &fill.paint);
            fill.or_else(|| path.stroke.as_ref().map(|stroke| &stroke.paint))
        }
        Item::Group(group) if group.transform == Affine::IDENTITY => paint_of(&group.items),
        _ => None,
    }
}

/// The colour `paint` shows at `at`; `None` for items repeated on a grid, and where a gradient paints
/// nothing.
fn colour_of(paint: &Paint, at: (f64, f64)) -> Option<ResolvedColor> {
    let (x, y) = at;
    let (stops, offset) = match paint {
        Paint::Solid(colour) => return Some(*colour),
        Paint::Linear(gradient) => {
            let p = gradient.transform.inverse()?.apply(Point::new(x, y));
            let (start, end) = (gradient.start, gradient.end);
            let (dx, dy) = (end.x - start.x, end.y - start.y);
            let run = dx * dx + dy * dy;
            let along = if run > 0.0 {
                ((p.x - start.x) * dx + (p.y - start.y) * dy) / run
            } else {
                1.0
            };
            (&gradient.stops, spread(gradient.spread, along))
        }
        Paint::Radial(gradient) => {
            let p = gradient.transform.inverse()?.apply(Point::new(x, y));
            (
                &gradient.stops,
                spread(gradient.spread, along_circles(gradient, p)?),
            )
        }
        Paint::Pattern(_) => return None,
    };
    Some(colour_at(stops, offset))
}

/// Where along a gradient that runs on past its ends as `spread` says the place `along` stands.
fn spread(spread: Spread, along: f64) -> f64 {
    match spread {
        Spread::Pad => along.clamp(0.0, 1.0),
        Spread::Reflect => {
            let turn = along.rem_euclid(2.0);
            turn.min(2.0 - turn)
        }
        Spread::Repeat => along.rem_euclid(1.0),
    }
}

/// Where along `gradient` the circle through `p` stands: the outermost of those between its focal circle and
/// its end circle, and on past them, whose radius is not negative.
fn along_circles(gradient: &RadialGradient, p: Point) -> Option<f64> {
    let (focus, center) = (gradient.focus(), gradient.center());
    let (dx, dy) = (center.x - focus.x, center.y - focus.y);
    let grows = gradient.radius() - gradient.focus_radius();
    let (px, py) = (p.x - focus.x, p.y - focus.y);
    // |p - t d| = r0 + t (r1 - r0), solved for t.
    let a = dx * dx + dy * dy - grows * grows;
    let half = px * dx + py * dy + gradient.focus_radius() * grows;
    let c = px * px + py * py - gradient.focus_radius() * gradient.focus_radius();
    let stands = |t: &f64| gradient.focus_radius() + t * grows >= 0.0;
    if a.abs() <= f64::EPSILON {
        return (half != 0.0).then(|| c / (2.0 * half)).filter(stands);
    }
    let under = half * half - a * c;
    if under < 0.0 {
        return None;
    }
    let root = under.sqrt();
    let (one, other) = ((half + root) / a, (half - root) / a);
    [one.max(other), one.min(other)].into_iter().find(stands)
}

#[cfg(test)]
mod tests;
