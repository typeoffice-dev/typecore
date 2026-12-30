//! How opaque an element is painted, by which soft edges tell its silhouette from its fill.

use typecore_draw::{GradientStop, Item, Paint};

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
        Item::Warp(warp) => faintest(&warp.source().items),
    }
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
