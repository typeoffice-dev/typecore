//! A box covering what items draw, for the region an SVG `<mask>` needs.
//!
//! A display list mask has no region: it shows the group wherever its
//! drawing allows. SVG's `<mask>` clips to a region (by default 10 % past
//! the masked element's box), so the writer states one in user space that
//! covers everything the mask's items draw; outside it the drawing is
//! transparent, which masks out the same points the region would.

use std::f64::consts::SQRT_2;
use std::sync::Arc;

use slideglance_draw::{Item, LineJoin, Rect};
use slideglance_font::FontFace;

use crate::error::SvgError;
use crate::glyphs;

/// A box covering everything `items` draw, in their user space; `None` when
/// they draw nothing.
pub(crate) fn covering(items: &[Item], faces: &[Arc<FontFace>]) -> Result<Option<Rect>, SvgError> {
    let mut out: Option<Rect> = None;
    for item in items {
        if let Some(rect) = item_covering(item, faces)? {
            out = Some(out.map_or(rect, |o| o.union(rect)));
        }
    }
    Ok(out)
}

fn item_covering(item: &Item, faces: &[Arc<FontFace>]) -> Result<Option<Rect>, SvgError> {
    Ok(match item {
        Item::Path(p) => {
            let bounds = p.path.control_bounds();
            // A stroke reaches half its width past the outline, more at a
            // miter corner (up to half the miter limit times the width) or a
            // square cap (half the width times the square root of two).
            let reach = p.stroke.as_ref().map_or(0.0, |s| {
                let corner = match s.join {
                    LineJoin::Miter => s.miter_limit().max(SQRT_2),
                    LineJoin::Round | LineJoin::Bevel => SQRT_2,
                };
                s.width() / 2.0 * corner
            });
            Some(Rect::new(
                bounds.x - reach,
                bounds.y - reach,
                bounds.width + 2.0 * reach,
                bounds.height + 2.0 * reach,
            ))
        }
        Item::Glyphs(run) => {
            let index = run.face().index();
            let face = faces.get(index).ok_or(SvgError::NoFace(index))?;
            let reach = run.stroke.as_ref().map_or(0.0, |s| {
                let corner = match s.join {
                    LineJoin::Miter => s.miter_limit().max(SQRT_2),
                    LineJoin::Round | LineJoin::Bevel => SQRT_2,
                };
                s.width() / 2.0 * corner
            });
            glyphs::covering(&glyphs::outline(run, face)).map(|b| {
                Rect::new(
                    b.x - reach,
                    b.y - reach,
                    b.width + 2.0 * reach,
                    b.height + 2.0 * reach,
                )
            })
        }
        Item::Picture(picture) => Some(picture.dest()),
        Item::Group(group) => {
            // A filter draws inside its region and nowhere else.
            let inner = match &group.filter {
                Some(filter) => Some(filter.region()),
                None => covering(&group.items, faces)?,
            };
            inner.map(|rect| group.transform.covering(rect))
        }
    })
}

#[cfg(test)]
mod tests {
    use slideglance_color::{ResolvedColor, Rgb};
    use slideglance_draw::{Affine, Fill, FillRule, Group, Paint, Path, PathItem, Stroke};

    use super::*;

    fn black() -> Paint {
        Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0))
    }

    fn square(x: f64, y: f64, side: f64) -> Path {
        Path::rect(Rect::new(x, y, side, side)).expect("a square")
    }

    #[test]
    fn a_stroke_widens_the_box_by_its_miter_reach() {
        let stroke = Stroke::new(black(), 2.0).expect("a stroke");
        let items = vec![Item::Path(PathItem::stroked(
            square(10.0, 10.0, 10.0),
            stroke,
        ))];
        // Half of 2 px times the default miter limit of 4.
        assert_eq!(
            covering(&items, &[]),
            Ok(Some(Rect::new(6.0, 6.0, 18.0, 18.0)))
        );
    }

    #[test]
    fn a_group_covers_its_items_mapped_through_its_transform() {
        let fill = Fill {
            paint: black(),
            rule: FillRule::NonZero,
        };
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            square(0.0, 0.0, 10.0),
            fill.clone(),
        ))]);
        group.transform = Affine::translate(5.0, 0.0).then(Affine::scale(2.0, 2.0));
        let items = vec![
            Item::Group(group),
            Item::Path(PathItem::filled(square(-5.0, -5.0, 1.0), fill)),
        ];
        // The group's square lands at 5..25 by 0..20.
        assert_eq!(
            covering(&items, &[]),
            Ok(Some(Rect::new(-5.0, -5.0, 30.0, 25.0)))
        );
    }

    #[test]
    fn nothing_drawn_covers_nothing() {
        assert_eq!(covering(&[], &[]), Ok(None));
    }
}
