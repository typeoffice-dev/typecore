//! How opaque an element is painted: by it soft edges tell its silhouette from its fill, and the
//! light on it the colour it falls on.

use std::slice;

use typecore_draw::{GradientStop, Item, Paint, PlanePaint, Solid, Surface};

/// The opacity under which a paint is taken for none, and the one an element is given whose painting
/// a filter inside it decides: its silhouette is then every pixel it paints.
const LEAST: f64 = 0.05;

/// The opacity of the faintest paint `items` are drawn with, from [`LEAST`] to 1.
///
/// The alpha of an element divided by it is the element's silhouette: 1 inside whatever is painted
/// there, and under a fill of one opacity the share the outline covers of each pixel at its edge. A
/// picture counts with the opacity it is drawn at, whatever its own pixels leave clear.
pub(super) fn faintest(items: &[Item]) -> f64 {
    least(items.iter().map(of_item)).max(LEAST)
}

fn least(opacities: impl Iterator<Item = f64>) -> f64 {
    opacities.fold(1.0, f64::min)
}

/// The one opacity `item` is painted in all over; `None` where its paints differ, and where a
/// filter, a mask or a picture's own pixels decide it.
pub(crate) fn even(item: &Item) -> Option<f64> {
    let one = slice::from_ref(item);
    let (faintest, strongest) = (faintest(one), strongest(one)?);
    (strongest - faintest < 1e-9).then_some(faintest)
}

/// The opacity of the strongest paint `items` are drawn with; `None` where something else than
/// their paints decides it.
fn strongest(items: &[Item]) -> Option<f64> {
    items.iter().try_fold(0.0, |most: f64, item| {
        let of_item = match item {
            Item::Path(path) => {
                let fill = path.fill.as_ref().map(|fill| strongest_of(&fill.paint));
                let stroke = path.stroke.as_ref().map(|line| strongest_of(&line.paint));
                fill.unwrap_or(Some(0.0))?.max(stroke.unwrap_or(Some(0.0))?)
            }
            Item::Group(group) if group.filter.is_none() && group.mask.is_none() => {
                group.opacity.get() * strongest(&group.items)?
            }
            _ => return None,
        };
        Some(most.max(of_item))
    })
}

fn strongest_of(paint: &Paint) -> Option<f64> {
    let along = |stops: &[GradientStop]| stops.iter().map(|s| s.color.alpha).fold(0.0, f64::max);
    match paint {
        Paint::Solid(color) => Some(color.alpha),
        Paint::Linear(gradient) => Some(along(gradient.stops.as_slice())),
        Paint::Radial(gradient) => Some(along(gradient.stops.as_slice())),
        Paint::Pattern(pattern) => strongest(&pattern.items),
    }
}

fn of_item(item: &Item) -> f64 {
    let painted = |fill: Option<&Paint>, stroke: Option<&Paint>| {
        least([fill, stroke].into_iter().flatten().map(of_paint))
    };
    match item {
        Item::Path(path) => painted(
            path.fill.as_ref().map(|fill| &fill.paint),
            path.stroke.as_ref().map(|stroke| &stroke.paint),
        ),
        Item::Glyphs(run) => painted(
            run.fill.as_ref().map(|fill| &fill.paint),
            run.stroke.as_ref().map(|stroke| &stroke.paint),
        ),
        Item::Picture(picture) => picture.opacity.get(),
        Item::Group(group) if group.filter.is_some() || group.mask.is_some() => 0.0,
        Item::Group(group) => group.opacity.get() * faintest(&group.items),
        Item::Warp(warp) => {
            let drawing = faintest(&warp.source().items);
            match warp.surface() {
                Surface::Sheet(_) => drawing,
                Surface::Solid(solid) => of_solid(solid, drawing),
            }
        }
    }
}

/// The opacity of the faintest plane of `solid`, whose drawing is `drawing` opaque.
fn of_solid(solid: &Solid, drawing: f64) -> f64 {
    let shades = solid.shades().iter().flat_map(|shades| shades.all());
    let painted = solid.planes().iter().map(|plane| match plane.paint {
        PlanePaint::Drawing => drawing,
        PlanePaint::Colour(colour) => colour.alpha,
    });
    least(shades.map(|(_, shade)| shade.alpha)) * least(painted)
}

fn of_paint(paint: &Paint) -> f64 {
    let along = |stops: &[GradientStop]| least(stops.iter().map(|s| s.color.alpha));
    match paint {
        Paint::Solid(color) => color.alpha,
        Paint::Linear(gradient) => along(gradient.stops.as_slice()),
        Paint::Radial(gradient) => along(gradient.stops.as_slice()),
        Paint::Pattern(pattern) => faintest(&pattern.items),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use typecore_color::{ResolvedColor, Rgb};

    use typecore_draw::{
        DisplayList, Fill, FillRule, Group, ImageData, Opacity, Path, PathItem, Picture, Rect,
    };

    use super::*;

    fn filled(alpha: f64) -> Item {
        let path = Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)).expect("a box");
        let paint = Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), alpha));
        Item::Path(PathItem::filled(
            path,
            Fill {
                paint,
                rule: FillRule::NonZero,
            },
        ))
    }

    #[test]
    fn the_faintest_paint_counts_through_the_groups_it_lies_in() {
        assert!((faintest(&[filled(1.0)]) - 1.0).abs() < 1e-9);
        assert!((faintest(&[filled(1.0), filled(0.5)]) - 0.5).abs() < 1e-9);
        let mut group = Group::new(vec![filled(0.5)]);
        group.opacity = Opacity::new(0.4).expect("an opacity");
        assert!((faintest(&[Item::Group(group)]) - 0.2).abs() < 1e-9);
        assert!((faintest(&[filled(0.0)]) - LEAST).abs() < 1e-9);
    }

    #[test]
    fn a_picture_counts_with_the_opacity_it_is_drawn_at() {
        let dest = Rect::new(0.0, 0.0, 10.0, 10.0);
        let mut list = DisplayList::new(10.0, 10.0).expect("a list");
        let image = ImageData::unread(Arc::from([0_u8; 4]));
        let id = list.add_image(image).expect("an id");
        let mut picture = Picture::new(id, dest, None).expect("a picture");
        assert!((faintest(&[Item::Picture(picture.clone())]) - 1.0).abs() < 1e-9);
        picture.opacity = Opacity::new(0.4).expect("an opacity");
        assert!((faintest(&[Item::Picture(picture)]) - 0.4).abs() < 1e-9);
    }
}
