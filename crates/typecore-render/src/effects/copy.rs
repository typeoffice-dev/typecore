//! A copy of an element's body drawn behind it: a scaled or skewed shadow, a
//! plain shadow kept out of the body's filter, a reflection.
//!
//! SlideGlance 1 drew these as SVG `<use>`s of the body; a display list
//! holds no references, so the body's items are cloned into the copy.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Fill, FillRule, Filter, FilterSpace, GradientStop, Group, Item, LinearGradient, Mask,
    MaskKind, Paint, Path, PathItem, Point, Primitive, Rect, Spread, Stops,
};

use crate::error::RenderError;
use crate::transform::Frame;

use super::chain::SHADOW_INK_SLACK;
use super::extent::{Extent, Lit, grown};
use super::graph::round_4;
use super::items_bbox;
use super::spec::Reflection;

/// A copy of the body under a transform and a filter, faded by a mask.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    /// `@dist` along `@dir`, in px.
    pub offset: (f64, f64),
    /// `@sx` and `@sy`.
    pub scale: (f64, f64),
    /// `@kx` and `@ky`, in degrees.
    pub skew: (f64, f64),
    /// `@algn`: which point of the element's box stays put.
    pub alignment: String,
    /// `@rotWithShape`: whether the copy turns and flips with the element.
    pub rotate_with_shape: bool,
    /// The filter the copy is drawn through, in the copy's own space.
    pub filter: Option<CopyFilter>,
    /// The reflection's fade, when the copy is one.
    pub fade: Option<Reflection>,
    /// How far under the element the fade begins, in px: at the line the copy is turned over about,
    /// half its distance from both.
    pub gap: f64,
    /// The radius of the blur, in px.
    pub blur: f64,
    /// Whether the copy is of the element without its glow and its soft edges.
    pub plain: bool,
    /// Whether a shape's words are left out of the copy.
    pub wordless: bool,
}

/// The filter of a copy.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyFilter {
    pub primitives: Vec<Primitive>,
    /// How far the filter draws past what it is given, in px.
    pub reach: f64,
    /// Whether its region goes by the element's box, with [`SHADOW_INK_SLACK`] round it, and not by
    /// SVG's default of half the box of what is drawn past each side. Either holds all that the
    /// filter draws.
    pub framed: bool,
    pub space: FilterSpace,
}

/// Where an `ST_RectAlignment` token puts the shadow's anchor on a box `w`
/// by `h`; the schema's default `b` stands for a token it does not name.
pub fn shadow_anchor(alignment: &str, w: f64, h: f64) -> (f64, f64) {
    match alignment {
        "tl" => (0.0, 0.0),
        "t" => (w / 2.0, 0.0),
        "tr" => (w, 0.0),
        "l" => (0.0, h / 2.0),
        "ctr" => (w / 2.0, h / 2.0),
        "r" => (w, h / 2.0),
        "bl" => (0.0, h),
        "br" => (w, h),
        _ => (w / 2.0, h),
    }
}

/// The map of a `scale` and a `skew` in degrees about the origin: each axis takes its own factor and
/// adds the other axis, unscaled, by the tangent of its skew, so `(x, y)` lands at
/// `(sx x + tan(kx) y, tan(ky) x + sy y)`.
///
/// Measured in PowerPoint 16.114's PDFs (`testing/powerpoint-probes/effects-and-words` of the
/// builder, `leaning-shadows`): the shadow of a 160 by 80 pt rectangle with `@sx` 150%, `@sy` 50% and
/// `@kx` 30 degrees at `bl` was 240 pt wide and its upper side, 40 pt over the lower one, stood
/// 46.2 pt to the left of it, the tangent of the whole 80 pt; `@sx` 50%, `@sy` 150% and `@ky`
/// 10 degrees at `br` lowered the right side by the tangent of the whole 160 pt. The letters of a
/// run lean alike.
pub fn scaled_and_skewed(scale: (f64, f64), skew: (f64, f64)) -> Affine {
    Affine::new([
        scale.0,
        libm::tan(skew.1.to_radians()),
        libm::tan(skew.0.to_radians()),
        scale.1,
        0.0,
        0.0,
    ])
}

/// [`scaled_and_skewed`] about the point of `about` that `alignment` names, then moved by `offset`.
pub fn laid_about(
    (about, alignment): (Rect, &str),
    scale: (f64, f64),
    skew: (f64, f64),
    offset: (f64, f64),
) -> Affine {
    let (ax, ay) = shadow_anchor(alignment, about.width, about.height);
    let (ax, ay) = (about.x + ax, about.y + ay);
    Affine::translate(offset.0 + ax, offset.1 + ay)
        .then(scaled_and_skewed(scale, skew))
        .then(Affine::translate(-ax, -ay))
}

impl Copy {
    /// The map of the copy: its scale and its skew about the point of `about` that `@algn` names,
    /// then the offset.
    pub fn transform(&self, about: Rect) -> Affine {
        laid_about((about, &self.alignment), self.scale, self.skew, self.offset)
    }

    /// From the box of an element placed by `frame` to the space its copy is laid in, and back. A
    /// copy that turns with the shape is laid in the element's own box. One that does not is laid
    /// on the page, about the box the turned element covers there: `@rotWithShape` 0 on a
    /// rectangle turned 30 degrees kept a `@dir` 0 shadow level and a `bl` shadow's skew upright in
    /// PowerPoint 16.113.4 (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx`
    /// slides 22 and 24), where `@rotWithShape` 1 turned both (21 and 23).
    fn page(&self, frame: &Frame) -> (Affine, Affine) {
        let turned = frame.rotation != 0.0 || frame.flip_h || frame.flip_v;
        if self.rotate_with_shape || !turned {
            return (Affine::IDENTITY, Affine::IDENTITY);
        }
        let (cx, cy) = (frame.w / 2.0, frame.h / 2.0);
        let flip = frame.flip();
        (
            Affine::rotate(frame.rotation, cx, cy).then(flip),
            flip.then(Affine::rotate(-frame.rotation, cx, cy)),
        )
    }

    /// [`Copy::transform`] about the element's outline, inside the group of the element `extent`
    /// places.
    pub fn framed_transform(&self, extent: &Extent<'_>) -> Affine {
        let (page, back) = self.page(extent.frame);
        back.then(self.transform(extent.outline(page))).then(page)
    }

    /// The box of all that [`Copy::items`] draws of `body`, nothing lit beside it; `None` for a body
    /// that draws nothing.
    pub(super) fn area(&self, extent: &Extent<'_>, body: &[Item]) -> Option<Rect> {
        let drawn = extent.faded(Affine::IDENTITY, &Lit::default(), 0.0);
        let reach = self.filter.as_ref().map_or(0.0, |filter| filter.reach);
        let all = grown(items_bbox(body)?.union(drawn), reach + 1.0);
        Some(self.framed_transform(extent).covering(all)).filter(|area| area.has_area())
    }

    /// The copy of `body`, which draws the element `extent` places and what `lit` says beside it,
    /// `past` px round them at most, in the element's own space; `None` where it draws nothing.
    pub fn items(
        &self,
        extent: &Extent<'_>,
        body: &[Item],
        lit: &Lit,
        past: f64,
    ) -> Result<Option<Item>, RenderError> {
        let Some(body_box) = items_bbox(body) else {
            return Ok(None);
        };
        let mut inner = Group::new(body.to_vec());
        if let Some(fade) = &self.fade {
            let Some(mask) = self.fade_mask(fade, extent, lit)? else {
                return Ok(None);
            };
            inner.mask = Some(Box::new(mask));
        }
        let mut copy = Group::new(vec![Item::Group(inner)]);
        copy.transform = self.framed_transform(extent);
        if let Some(f) = &self.filter {
            let own = match f.framed {
                true => grown(
                    Rect::new(0.0, 0.0, extent.frame.w, extent.frame.h),
                    (f.reach + SHADOW_INK_SLACK).ceil(),
                ),
                false => half_past(body_box),
            };
            let drawn = extent.faded(Affine::IDENTITY, lit, 0.0);
            let region = own.union(grown(drawn, f.reach + past));
            if !region.has_area() {
                return Ok(None);
            }
            copy.filter = Some(Box::new(
                Filter::new(region, f.primitives.clone())?.with_space(f.space),
            ));
        }
        Ok(Some(Item::Group(copy)))
    }

    /// A reflection's fade as a mask over the reflected body: its alpha runs from
    /// `@stA` at `@stPos` to `@endA` at `@endPos` along `@fadeDir`, as shares of
    /// the box [`Extent::faded`] answers for [`Copy::gap`], as the copy turns it over, and stays
    /// level before and after. PowerPoint 16.114 let the fade of a copy 40 and 80 pt away begin 20
    /// and 40 pt short of it whatever the copy's direction, half as far for a copy half as high and
    /// at its other end for one not turned over (`testing/powerpoint-probes/reflections`,
    /// `reflections-away`).
    ///
    /// The fade lies on the space the copy is laid in, so the mask, which stands inside the copy,
    /// is carried back through its map. `None` where that map leaves nothing to draw.
    fn fade_mask(
        &self,
        fade: &Reflection,
        extent: &Extent<'_>,
        lit: &Lit,
    ) -> Result<Option<Mask>, RenderError> {
        let (page, _) = self.page(extent.frame);
        let laid = self.transform(extent.outline(page));
        let Some(back) = laid.then(page).inverse() else {
            return Ok(None);
        };
        let faded = extent.faded(page, lit, self.gap);
        let (dy, dx) = libm::sincos(fade.fade_direction.to_radians());
        let along = faded.corners().map(|corner| {
            let at = laid.apply(corner);
            at.x * dx + at.y * dy
        });
        let first = along.iter().copied().fold(f64::INFINITY, f64::min);
        let last = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if last <= first {
            return Ok(None);
        }
        let white = |alpha: f64| {
            ResolvedColor::new(Rgb::new(255, 255, 255), round_4(alpha.clamp(0.0, 1.0)))
        };
        let start = round_4(fade.start_position.clamp(0.0, 1.0));
        let end = round_4(fade.end_position.clamp(0.0, 1.0)).max(start);
        let stops = Stops::new(vec![
            GradientStop {
                offset: start,
                color: white(fade.start_alpha),
            },
            GradientStop {
                offset: end,
                color: white(fade.end_alpha),
            },
        ])?;
        let gradient = Paint::Linear(Box::new(LinearGradient {
            start: Point::new(first * dx, first * dy),
            end: Point::new(last * dx, last * dy),
            stops,
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        }));
        let rect = PathItem::filled(
            Path::rect(half_past(laid.covering(faded)))?,
            Fill {
                paint: gradient,
                rule: FillRule::NonZero,
            },
        );
        let mut on_copy = Group::new(vec![Item::Path(rect)]);
        on_copy.transform = back;
        Ok(Some(Mask {
            kind: MaskKind::Luminance,
            items: vec![Item::Group(on_copy)],
        }))
    }
}

/// SVG's default filter region: half the box past each side.
pub fn half_past(b: Rect) -> Rect {
    Rect::new(
        b.x - b.width / 2.0,
        b.y - b.height / 2.0,
        b.width * 2.0,
        b.height * 2.0,
    )
}
