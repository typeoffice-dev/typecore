//! A 3D bar filled with a picture (`a:blipFill`), laid on its faces as `c:pictureOptions` says.
//!
//! `testing/powerpoint-probes/chart-3d`, `pictures`: PowerPoint 16.114 for Mac stretched the
//! picture over each face of a column the options name, its top at the face's top and its left
//! at the face's left as the viewer sees it, lit as the face is: the front and the back under
//! `c:applyToFront`, the sides under `c:applyToSides`, the top and the bottom under
//! `c:applyToEnd`, each true unless stated. A face the options leave out drew the picture's
//! mean colour, lit (867653 for a picture of four quadrants whose mean is 857653). Under
//! `c:pictureFormat` `stack` the copies stood one on another from the bar's base, each as tall
//! as its face is wide times the picture's proportions; a cylinder wrapped the picture round
//! its front.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, EdgeMode, FillRule, Group, Item, Path, PathBuilder, Rect as DrawRect,
};
use typecore_model::chart::{ChartPictureOptions, ChartSeries, PictureFormat};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::faces::Budget;
use super::light::Light;
use super::space::{P3, Space};
use crate::chart::context::Chart;
use crate::error::RenderError;
use crate::page_pictures::PagePictures;
use crate::spec::FillSpec;
use crate::spec::{fill::PictureSpec, fill::RelRect};

/// The most pictures one chart's points are filled with, all of them looked through for its like
/// whenever a point states one.
const MAX_PICTURES: usize = 64;

const PICTURES_CUT: &str =
    "a 3D chart filled with more pictures than the renderer reads, the rest drawn in colour";

/// The most copies one face of a stacked picture repeats.
const MAX_COPIES: f64 = 200.0;
/// How far a face's picture reaches past its edges, px.
const SEAM_PX: f64 = 0.5;

/// A series' picture and how its bars' faces take it.
pub(super) struct Picture {
    spec: Box<PictureSpec>,
    front: bool,
    sides: bool,
    end: bool,
    /// The length of one copy of a stacked picture along the values, in box units of the
    /// face's width, or `None` for one copy stretched over the face.
    stack: Option<f64>,
    /// The picture's mean colour, which a face the options leave out draws.
    mean: Option<ResolvedColor>,
}

/// Which faces of a bar a face is, for `c:pictureOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Front,
    Side,
    End,
}

impl Picture {
    /// The picture `spec` under `options`, its mean colour found among the page's `pictures`.
    pub(super) fn new(
        spec: Box<PictureSpec>,
        options: Option<&ChartPictureOptions>,
        pictures: &PagePictures,
    ) -> Self {
        let front = options.and_then(|o| o.apply_to_front).unwrap_or(true);
        let sides = options.and_then(|o| o.apply_to_sides).unwrap_or(true);
        let end = options.and_then(|o| o.apply_to_end).unwrap_or(true);
        let (pw, ph) = (
            f64::from(spec.data.image.width),
            f64::from(spec.data.image.height),
        );
        let stack = match options.and_then(|o| o.format) {
            Some(PictureFormat::Stack | PictureFormat::StackScale) if pw > 0.0 && ph > 0.0 => {
                Some(ph / pw)
            }
            _ => None,
        };
        let mean = if front && sides && end {
            None
        } else {
            pictures.mean(&spec.data.image)
        };
        Self {
            spec,
            front,
            sides,
            end,
            stack,
            mean,
        }
    }

    fn applies(&self, part: Part) -> bool {
        match part {
            Part::Front => self.front,
            Part::Side => self.sides,
            Part::End => self.end,
        }
    }

    /// The items of the face `corners` with outward `normal`, a face of `part` of the solid
    /// from `lo` to `hi`, round about its upright axis when `round`: the picture over it and
    /// the shade of its light, or the picture's mean colour lit.
    pub(super) fn face(
        &self,
        chart: &Chart<'_, '_>,
        (space, light): (&Space, &Light),
        (corners, normal, part): (&[P3], P3, Part),
        (lo, hi, round): (P3, P3, bool),
        budget: &mut Budget,
    ) -> Result<Vec<Item>, RenderError> {
        let outline = page_path(space, corners, 0.0)?;
        if !self.applies(part) {
            let Some(mean) = self.mean else {
                return Ok(Vec::new());
            };
            let fill = light.fill(space, corners, normal, mean);
            return Ok(chart
                .env
                .path_item(outline, Some(&fill), None)?
                .into_iter()
                .collect());
        }
        // The clip reaches past the face by a seam's width, so neighbouring faces of a round
        // bar leave no line of the background between them.
        let grown = page_path(space, corners, SEAM_PX)?;
        // The face's own axes: across it left to right as seen, and up it.
        let (origin, across, up) = face_axes(normal, corners, (lo, hi), round);
        let mut copies = Vec::new();
        let up_len = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        let across_len =
            (across[0] * across[0] + across[1] * across[1] + across[2] * across[2]).sqrt();
        // A face lying flat (a top or a bottom) keeps one copy.
        let flat = normal[1].abs() >= normal[0].abs().max(normal[2].abs());
        match self.stack.filter(|_| !flat) {
            Some(ratio) if up_len > 0.0 && across_len > 0.0 => {
                let copy = across_len * ratio;
                let count = (up_len / copy).ceil().clamp(1.0, MAX_COPIES) as usize;
                for k in 0..count {
                    let from = k as f64 * copy / up_len;
                    let base = add(origin, scale(up, from));
                    copies.push((base, across, scale(up, copy / up_len)));
                }
            }
            _ => {
                copies.push((origin, across, up));
                // A face of a round solid crossing the picture's right edge shows the start
                // of the next copy past it.
                if round && !flat {
                    copies.push((add(origin, across), across, up));
                }
            }
        }
        // Copies past the chart's budget leave the face to one stretched copy, and a face
        // past it to its solid colour.
        if !budget.take(copies.len()) {
            copies.truncate(1);
            if !budget.take(1) {
                return Ok(Vec::new());
            }
        }
        let mut body: Vec<Item> = Vec::new();
        for (base, across, up) in copies {
            body.extend(stretched(chart, space, &self.spec, (base, across, up))?);
        }
        let (shade, alpha) = shade(light.shares(normal, corners));
        if alpha > 0.0 {
            let fill = FillSpec::Solid(ResolvedColor { rgb: shade, alpha });
            body.extend(chart.env.path_item(grown.clone(), Some(&fill), None)?);
        }
        let mut group = Group::new(body);
        group.clip = Some(Clip {
            path: grown,
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        });
        Ok(vec![Item::Group(group)])
    }
}

/// The colour laid over a picture, and how strongly, so that it keeps `kept` of its own colours
/// and gains `white`: a grey over a face the light leaves darker, white over a brighter one.
fn shade((kept, white): (f64, f64)) -> (Rgb, f64) {
    let lost = (1.0 - kept).max(0.0);
    if white >= lost {
        return (Rgb::new(255, 255, 255), white.min(1.0));
    }
    // Between 0 and 255: `white` is less than `lost`.
    let grey = (255.0 * white / lost).round() as u8;
    (Rgb::new(grey, grey, grey), lost)
}

/// The picture stretched over the parallelogram from `base` along `across` and `up`, its top
/// at `base + up`.
fn stretched(
    chart: &Chart<'_, '_>,
    space: &Space,
    spec: &PictureSpec,
    (base, across, up): (P3, P3, P3),
) -> Result<Option<Item>, RenderError> {
    let top_left = space.page(add(base, up));
    let top_right = space.page(add(add(base, up), across));
    let bottom_left = space.page(base);
    // The unit square's x runs along `across`, its y down from the top.
    let map = Affine::new([
        top_right.x - top_left.x,
        top_right.y - top_left.y,
        bottom_left.x - top_left.x,
        bottom_left.y - top_left.y,
        top_left.x,
        top_left.y,
    ]);
    let mut picture = spec.clone();
    picture.tile = None;
    picture.stretch = Some(RelRect::default());
    let fill = FillSpec::Picture(Box::new(picture));
    let unit = Path::rect(DrawRect::new(0.0, 0.0, 1.0, 1.0))?;
    let Some(item) = chart.env.path_item(unit, Some(&fill), None)? else {
        return Ok(None);
    };
    let mut group = Group::new(vec![item]);
    group.transform = map;
    Ok(Some(Item::Group(group)))
}

/// The pictures one chart's points fill with, each resolved once however many points name it: a
/// point's own fill equal to one seen before takes what that one resolved.
#[derive(Default)]
pub(super) struct Pictures<'a> {
    seen: Vec<Seen<'a>>,
    /// How many fills were resolved, for the tests.
    resolved: usize,
}

struct Seen<'a> {
    fill: &'a a::BlipFillProperties,
    spec: Option<Box<PictureSpec>>,
}

impl<'a> Pictures<'a> {
    /// The picture `fill` draws under `options`; `None` for a fill that resolves to none, and
    /// for one past [`MAX_PICTURES`].
    fn picture(
        &mut self,
        chart: &Chart<'_, '_>,
        fill: &'a a::BlipFillProperties,
        options: Option<&ChartPictureOptions>,
    ) -> Result<Option<Picture>, RenderError> {
        let at = match self.seen.iter().position(|s| *s.fill == *fill) {
            Some(at) => at,
            None if self.seen.len() >= MAX_PICTURES => {
                chart.env.note(PICTURES_CUT);
                return Ok(None);
            }
            None => {
                self.resolved += 1;
                let spec = match chart.env.fill(Some(Fill::Picture(fill)))? {
                    Some(FillSpec::Picture(spec)) => Some(spec),
                    _ => None,
                };
                self.seen.push(Seen { fill, spec });
                self.seen.len() - 1
            }
        };
        let spec = self.seen[at].spec.clone();
        Ok(spec.map(|spec| Picture::new(spec, options, &chart.env.pictures)))
    }
}

/// The picture the points of `series` draw that state neither a `c:spPr` nor picture options.
pub(super) fn series_picture<'a>(
    chart: &Chart<'_, '_>,
    series: &'a ChartSeries<'a>,
    pictures: &mut Pictures<'a>,
) -> Result<Option<Picture>, RenderError> {
    match series.look.fill {
        Some(Fill::Picture(fill)) => pictures.picture(chart, fill, series.picture_options.as_ref()),
        _ => Ok(None),
    }
}

/// The picture point `index` of `series` draws when the point has a `c:spPr` or picture options
/// of its own (`None` when it has neither): its own picture fill under its options, and
/// no picture where its fill is of another kind or it states none.
/// `pictures` slide 11: a `c:dPt` stating only `c:pictureOptions` on a series filled with a
/// picture drew its column whole in the automatic colour, lit.
pub(super) fn point_picture<'a>(
    chart: &Chart<'_, '_>,
    series: &'a ChartSeries<'a>,
    index: u32,
    pictures: &mut Pictures<'a>,
) -> Result<Option<Option<Picture>>, RenderError> {
    let Some(point) = series
        .points_at(index)
        .iter()
        .find(|p| p.look.is_some() || p.picture_options.is_some())
    else {
        return Ok(None);
    };
    let options = point
        .picture_options
        .as_ref()
        .or(series.picture_options.as_ref());
    Ok(Some(match point.look.and_then(|look| look.fill) {
        Some(Fill::Picture(fill)) => pictures.picture(chart, fill, options)?,
        Some(_) | None => None,
    }))
}

/// The face's origin (its bottom left as the viewer sees it) and its axes across and up, for
/// a face `corners` with outward `normal` on the solid from `lo` to `hi`: a face lying flat
/// runs from the front back, an upright face across its width and up. The picture wraps the
/// front half of a round solid: each upright face of it takes the share of the picture its
/// edges' angles about the solid's axis span, from the left at -90 degrees to the right at 90,
/// and repeats round the back.
fn face_axes(normal: P3, corners: &[P3], (lo, hi): (P3, P3), round: bool) -> (P3, P3, P3) {
    let (dx, dy, dz) = (hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    let (x, y, z) = (normal[0].abs(), normal[1].abs(), normal[2].abs());
    if round
        && !(y >= x && y >= z)
        && let Some(axes) = wrapped(corners, lo, hi)
    {
        return axes;
    }
    if y >= x && y >= z {
        // A top runs from the front back, a bottom from the back to the front.
        if normal[1] >= 0.0 {
            ([lo[0], hi[1], lo[2]], [dx, 0.0, 0.0], [0.0, 0.0, dz])
        } else {
            ([lo[0], lo[1], hi[2]], [dx, 0.0, 0.0], [0.0, 0.0, -dz])
        }
    } else if x > z && !round {
        // A right side runs from the front back, a left side from the back to the front.
        if normal[0] >= 0.0 {
            ([hi[0], lo[1], lo[2]], [0.0, 0.0, dz], [0.0, dy, 0.0])
        } else {
            ([lo[0], lo[1], hi[2]], [0.0, 0.0, -dz], [0.0, dy, 0.0])
        }
    } else if normal[2] <= 0.0 {
        // A front faces the viewer (`z` runs into the depth), a back away from it.
        (lo, [dx, 0.0, 0.0], [0.0, dy, 0.0])
    } else {
        ([hi[0], lo[1], hi[2]], [-dx, 0.0, 0.0], [0.0, dy, 0.0])
    }
}

/// The axes of an upright face `corners` of the round solid from `lo` to `hi` that lay the
/// share of the picture its edges' angles span over it; `None` for a face of no width.
fn wrapped(corners: &[P3], lo: P3, hi: P3) -> Option<(P3, P3, P3)> {
    let (cx, cz) = (f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[2], hi[2]));
    // The face's two corners at its foot, ordered by their angle about the axis: 0 at the
    // front, growing to the right.
    let foot = corners.iter().map(|c| c[1]).fold(f64::INFINITY, f64::min);
    let mut base: Vec<(f64, P3)> = corners
        .iter()
        .filter(|c| (c[1] - foot).abs() <= 1e-9 * (1.0 + foot.abs()))
        .map(|c| (libm::atan2(c[0] - cx, cz - c[2]), *c))
        .collect();
    base.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (&(a0, left), &(a1, right)) = (base.first()?, base.last()?);
    let half = std::f64::consts::FRAC_PI_2;
    let share = |a: f64| (a + half) / (2.0 * half);
    // The picture repeats round the back: a face past the right edge takes the copy that
    // follows (`pictures` slide 7, turned 20 degrees, showed the left edge's colour again
    // at the right of each cylinder).
    let turns = share(a0).floor();
    let (u0, u1) = (share(a0) - turns, share(a1) - turns);
    if u1 - u0 <= 1e-9 {
        return None;
    }
    let chord = [right[0] - left[0], 0.0, right[2] - left[2]];
    let across = scale(chord, 1.0 / (u1 - u0));
    let origin = add([left[0], lo[1], left[2]], scale(across, -u0));
    Some((origin, across, [0.0, hi[1] - lo[1], 0.0]))
}

/// The part of a bar a face with outward `normal` is, the bar a box when `boxed`: a round
/// bar's lateral faces are all its front, which the picture wraps.
pub(super) fn part_of(normal: P3, boxed: bool) -> Part {
    let (x, y, z) = (normal[0].abs(), normal[1].abs(), normal[2].abs());
    if y >= x && y >= z {
        Part::End
    } else if boxed && x > z {
        Part::Side
    } else {
        Part::Front
    }
}

/// The face `corners` on the page, each corner pushed `grow` px out from the face's middle.
fn page_path(space: &Space, corners: &[P3], grow: f64) -> Result<Path, RenderError> {
    let points: Vec<(f64, f64)> = corners
        .iter()
        .map(|c| {
            let p = space.page(*c);
            (p.x, p.y)
        })
        .collect();
    let n = points.len().max(1) as f64;
    let (cx, cy) = (
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let mut path = PathBuilder::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        let len = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
        let k = if len > 0.0 { grow / len } else { 0.0 };
        let p = (x + (x - cx) * k, y + (y - cy) * k);
        if i == 0 {
            path.move_to(p.0, p.1);
        } else {
            path.line_to(p.0, p.1);
        }
    }
    path.close();
    Ok(path.finish()?)
}

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

#[cfg(test)]
mod tests {
    use std::iter;

    use typecore_model::chart::{ChartData, ChartDataPoint, ChartSeries, ShapeLook};
    use typecore_model::resolve::Fill;
    use typecore_model::schema::a;

    use super::{MAX_PICTURES, PICTURES_CUT, Pictures, point_picture};
    use crate::chart::rig::Rig;
    use crate::test_support::{png, xml};

    /// A series whose points are filled with `fills`, one each.
    fn filled<'a>(fills: impl Iterator<Item = &'a a::BlipFillProperties>) -> ChartSeries<'a> {
        let point = |(idx, fill)| ChartDataPoint {
            idx,
            look: Some(ShapeLook {
                fill: Some(Fill::Picture(fill)),
                ..ShapeLook::default()
            }),
            ..ChartDataPoint::default()
        };
        ChartSeries {
            data_points: (0..).zip(fills).map(point).collect(),
            ..ChartSeries::default()
        }
    }

    /// A thousand points filled with the same picture resolve it once.
    #[test]
    fn points_sharing_a_picture_resolve_it_once() {
        let fill: a::BlipFillProperties = xml(
            r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
        );
        let series = filled(iter::repeat_n(&fill, 1000));
        let rig = Rig::with_picture(png(32, 32, 8, 2, None));
        let resolved = rig.with(&ChartData::default(), |c| {
            let mut pictures = Pictures::default();
            for idx in 0..1000 {
                let drawn = point_picture(c, &series, idx, &mut pictures).expect("a picture");
                assert!(matches!(drawn, Some(Some(_))));
            }
            pictures.resolved
        });
        assert_eq!(resolved, 1);
    }

    /// Points that each state another picture draw as many as the chart reads.
    #[test]
    fn a_chart_reads_a_bounded_number_of_pictures() {
        let fills: Vec<a::BlipFillProperties> = (0..4 * MAX_PICTURES)
            .map(|dpi| {
                xml(&format!(
                    r#"<a:blipFill dpi="{dpi}"><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#
                ))
            })
            .collect();
        let series = filled(fills.iter());
        let rig = Rig::with_picture(png(32, 32, 8, 2, None));
        rig.with(&ChartData::default(), |c| {
            let mut pictures = Pictures::default();
            let drawn = (0..series.data_points.len() as u32)
                .filter(|idx| {
                    let point = point_picture(c, &series, *idx, &mut pictures);
                    matches!(point.expect("a picture"), Some(Some(_)))
                })
                .count();
            assert_eq!((drawn, pictures.resolved), (MAX_PICTURES, MAX_PICTURES));
            assert_eq!(c.env.sink.borrow().notes, [PICTURES_CUT]);
        });
    }
}
