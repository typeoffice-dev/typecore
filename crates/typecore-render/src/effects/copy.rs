//! A copy of an element's body drawn behind it: a scaled or skewed shadow, a
//! plain shadow kept out of the body's filter, a reflection.
//!
//! SlideGlance 1 drew these as SVG `<use>`s of the body; a display list
//! holds no references, so the body's items are cloned into the copy.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, Fill, FillRule, Filter, FilterSpace, GradientStop, Group, Item, LinearGradient, Mask,
    MaskKind, Paint, Path, PathItem, Point, Primitive, Rect, Spread, Stops,
};

use crate::error::RenderError;
use crate::fill::gradient::bbox_map;
use crate::transform::Frame;

use super::graph::round_4;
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
}

/// The filter of a copy: its primitives, and its region, either the copy's
/// box widened by `pad` px or SVG's default of half the box past each side.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyFilter {
    pub primitives: Vec<Primitive>,
    pub pad: Option<f64>,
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

impl Copy {
    /// The map of the copy for an element `w` by `h` px: the skew first, the
    /// scale second and the offset last, about the point of the box `@algn`
    /// names.
    ///
    /// Measured in PowerPoint 16.113.2's PDF export: a 201.6 by 144 pt
    /// rectangle whose shadow of `@sy` 50% and `@kx` -20 degrees stands at
    /// `bl` reached 52.6 pt past the rectangle's right side (the skew of its
    /// whole 144 pt height, 52.4 pt, where scaling first leans it half as
    /// far), and one of `@sy` -60% and `@kx` 20 degrees at `b` leaned left
    /// below the rectangle as far, where scaling first leans it right.
    pub fn transform(&self, w: f64, h: f64) -> Affine {
        let (ax, ay) = shadow_anchor(&self.alignment, w, h);
        let mut at = Affine::translate(self.offset.0 + ax, self.offset.1 + ay);
        if self.scale.0 != 1.0 || self.scale.1 != 1.0 {
            at = at.then(Affine::scale(self.scale.0, self.scale.1));
        }
        if self.skew.1 != 0.0 {
            at = at.then(Affine::skew_y(self.skew.1));
        }
        if self.skew.0 != 0.0 {
            at = at.then(Affine::skew_x(self.skew.0));
        }
        at.then(Affine::translate(-ax, -ay))
    }

    /// [`Copy::transform`] inside the group of an element placed by `frame`.
    /// A copy that turns with the shape takes it in the element's own box.
    /// One that does not is laid on the page about the bounding box of the
    /// turned element, so the element's turn and flips are undone around it:
    /// `@rotWithShape` 0 on a rectangle turned 30 degrees kept a `@dir` 0
    /// shadow level and a `bl` shadow's skew upright in PowerPoint 16.113.4
    /// (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slides 22 and 24), where
    /// `@rotWithShape` 1 turned both (21 and 23).
    pub fn framed_transform(&self, frame: &Frame) -> Affine {
        let (w, h) = (frame.w, frame.h);
        let turned = frame.rotation != 0.0 || frame.flip_h || frame.flip_v;
        if self.rotate_with_shape || !turned {
            return self.transform(w, h);
        }
        let (sin, cos) = libm::sincos(frame.rotation.to_radians());
        let bw = (w * cos).abs() + (h * sin).abs();
        let bh = (w * sin).abs() + (h * cos).abs();
        let (bx, by) = ((w - bw) / 2.0, (h - bh) / 2.0);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let flip = frame.flip();
        // Flip and turn the body as the element's group does, lay the copy on
        // the page about the turned box, then undo the turn and the flip the
        // enclosing group applies after this.
        flip.then(Affine::rotate(-frame.rotation, cx, cy))
            .then(Affine::translate(bx, by))
            .then(self.transform(bw, bh))
            .then(Affine::translate(-bx, -by))
            .then(Affine::rotate(frame.rotation, cx, cy))
            .then(flip)
    }

    /// The copy's items for an element placed by `frame` whose body draws
    /// `body`, in the element's own space; `body_box` is the body's bounding
    /// box, which a reflection's fade is laid over.
    pub fn items(
        &self,
        frame: &Frame,
        body: &[Item],
        body_box: Rect,
    ) -> Result<Option<Item>, RenderError> {
        let (w, h) = (frame.w, frame.h);
        let mut inner = Group::new(body.to_vec());
        if let Some(fade) = &self.fade {
            if !body_box.has_area() {
                return Ok(None);
            }
            inner.mask = Some(Box::new(fade_mask(fade, body_box)?));
        }
        let mut copy = Group::new(vec![Item::Group(inner)]);
        copy.transform = self.framed_transform(frame);
        if let Some(f) = &self.filter {
            let region = match f.pad {
                Some(pad) => Rect::new(-pad, -pad, w + 2.0 * pad, h + 2.0 * pad),
                None => half_past(body_box),
            };
            if !region.has_area() {
                return Ok(None);
            }
            copy.filter = Some(Box::new(
                Filter::new(region, f.primitives.clone())?.with_space(f.space),
            ));
        }
        Ok(Some(Item::Group(copy)))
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

/// A reflection's fade as a mask over the reflected body: its alpha runs from
/// `@stA` at `@stPos` to `@endA` at `@endPos` along `@fadeDir`, as fractions
/// of the reflected box. Measured in PowerPoint: a reflection with `stA` 0.6
/// and `endPos` 0.9 was 0.6 opaque at the mirror line and clear 0.9 of the
/// shape's height below it, falling linearly between.
///
/// The mask sits inside the copy's transform, so the direction is carried
/// back through the copy's linear part into the body's own unit box.
fn fade_mask(r: &Reflection, body_box: Rect) -> Result<Mask, RenderError> {
    let (kx, ky) = (
        libm::tan(r.skew.0.to_radians()),
        libm::tan(r.skew.1.to_radians()),
    );
    let (sx, sy) = r.scale;
    // scale(sx, sy) skewY(ky) skewX(kx), as `Copy::transform`.
    let l = [[sx, sx * kx], [sy * ky, sy * (1.0 + ky * kx)]];
    let v = (
        libm::cos(r.fade_direction.to_radians()),
        libm::sin(r.fade_direction.to_radians()),
    );
    let u = (l[0][0] * v.0 + l[1][0] * v.1, l[0][1] * v.0 + l[1][1] * v.1);
    let len2 = (u.0 * u.0 + u.1 * u.1).max(f64::EPSILON);
    let along = [0.0, u.0, u.1, u.0 + u.1];
    let (lo, hi) = along
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        });
    let white =
        |alpha: f64| ResolvedColor::new(Rgb::new(255, 255, 255), round_4(alpha.clamp(0.0, 1.0)));
    let start = round_4(r.start_position.clamp(0.0, 1.0));
    let end = round_4(r.end_position.clamp(0.0, 1.0)).max(start);
    let stops = Stops::new(vec![
        GradientStop {
            offset: start,
            color: white(r.start_alpha),
        },
        GradientStop {
            offset: end,
            color: white(r.end_alpha),
        },
    ])?;
    let gradient = Paint::Linear(Box::new(LinearGradient {
        start: Point::new(round_4(u.0 * lo / len2), round_4(u.1 * lo / len2)),
        end: Point::new(round_4(u.0 * hi / len2), round_4(u.1 * hi / len2)),
        stops,
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    }));
    let rect = PathItem::filled(
        Path::rect(Rect::new(-0.5, -0.5, 2.0, 2.0))?,
        Fill {
            paint: gradient,
            rule: FillRule::NonZero,
        },
    );
    let mut unit = Group::new(vec![Item::Path(rect)]);
    unit.transform = bbox_map(body_box);
    Ok(Mask {
        kind: MaskKind::Luminance,
        items: vec![Item::Group(unit)],
    })
}
