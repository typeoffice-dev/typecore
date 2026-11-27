//! Where a press on a drawn slide follows a link: every linked group and
//! glyph run of the drawing with the box it covers on the slide, read off
//! the display list the way [`super::element_boxes`] reads the elements, so
//! a viewer tests its pointer against the same areas the PDF backend writes
//! its link annotations over.

use std::slice;
use std::sync::Arc;

use slideglance_draw::{Affine, DisplayList, Item, Link, Rect};
use slideglance_font::FontFace;
use typecore_text::outline::{MissingFace, covering};

use super::intersection;

/// A link and the box on the slide (px from the top left) a press on it
/// falls in.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkArea {
    pub area: Rect,
    pub link: Link,
}

/// Every link of `list` with its area, in drawing order: a group before
/// the links drawn inside it. Glyph runs are outlined from `faces`
/// (`faces[i]` for the list's face `i`).
///
/// # Errors
///
/// [`MissingFace`] for a glyph run whose face `faces` does not hold.
pub fn link_areas(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
) -> Result<Vec<LinkArea>, MissingFace> {
    let mut out = Vec::new();
    walk(&list.items, Affine::IDENTITY, faces, &mut out)?;
    Ok(out)
}

/// The link a press at the slide point `(x, y)` follows: of the areas that
/// hold the point, the one drawn last, so a linked run of text wins over a
/// link on the shape it is drawn in, as it is drawn over it. `None` where
/// no link's area holds the point.
///
/// # Errors
///
/// [`MissingFace`] for a glyph run whose face `faces` does not hold.
pub fn link_at(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    x: f64,
    y: f64,
) -> Result<Option<Link>, MissingFace> {
    Ok(link_areas(list, faces)?
        .into_iter()
        .rev()
        .find(|a| {
            let r = a.area;
            x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom()
        })
        .map(|a| a.link))
}

fn walk(
    items: &[Item],
    at: Affine,
    faces: &[Arc<FontFace>],
    out: &mut Vec<LinkArea>,
) -> Result<(), MissingFace> {
    for item in items {
        match item {
            Item::Group(group) => {
                let inner = at.then(group.transform);
                if let Some(link) = &group.link {
                    let drawn = match &group.filter {
                        Some(filter) => Some(filter.region()),
                        None => covering(&group.items, faces)?,
                    };
                    let drawn = match (&group.clip, drawn) {
                        (Some(clip), Some(rect)) => intersection(rect, clip.path.control_bounds()),
                        (_, drawn) => drawn,
                    };
                    if let Some(rect) = drawn {
                        out.push(LinkArea {
                            area: inner.covering(rect),
                            link: link.clone(),
                        });
                    }
                }
                walk(&group.items, inner, faces, out)?;
            }
            Item::Glyphs(run) => {
                if let (Some(link), Some(rect)) =
                    (&run.link, covering(slice::from_ref(item), faces)?)
                {
                    out.push(LinkArea {
                        area: at.covering(rect),
                        link: link.clone(),
                    });
                }
            }
            Item::Path(_) | Item::Picture(_) | Item::Warp(_) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use slideglance_color::{ResolvedColor, Rgb};
    use slideglance_draw::{Fill, FillRule, Group, Jump, Paint, Path, PathItem, Run};

    use super::*;

    fn square(x: f64, y: f64, side: f64) -> Item {
        let fill = Fill {
            paint: Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0)),
            rule: FillRule::NonZero,
        };
        Item::Path(PathItem::filled(
            Path::rect(Rect::new(x, y, side, side)).expect("a square"),
            fill,
        ))
    }

    fn linked(items: Vec<Item>, link: Link) -> Item {
        let mut group = Group::new(items);
        group.link = Some(link);
        Item::Group(group)
    }

    fn list(items: Vec<Item>) -> DisplayList {
        let mut list = DisplayList::new(960.0, 540.0).expect("a list");
        list.items = items;
        list
    }

    #[test]
    fn a_press_follows_the_link_drawn_last_where_two_hold_it() {
        let file = Link::File("report.xlsx".to_owned());
        let next = Link::Internal(Jump::Next);
        let mut moved = Group::new(vec![linked(vec![square(0.0, 0.0, 10.0)], next.clone())]);
        moved.transform = Affine::translate(100.0, 100.0);
        let drawn = list(vec![
            linked(
                vec![square(100.0, 100.0, 200.0), Item::Group(moved)],
                file.clone(),
            ),
            linked(
                vec![square(500.0, 0.0, 10.0)],
                Link::Run(Run::Macro("M".to_owned())),
            ),
        ]);
        let areas = link_areas(&drawn, &[]).expect("no text");
        assert_eq!(areas.len(), 3);
        assert_eq!(areas[1].area, Rect::new(100.0, 100.0, 10.0, 10.0));
        // The inner link is drawn over the outer one.
        assert_eq!(link_at(&drawn, &[], 105.0, 105.0), Ok(Some(next)));
        assert_eq!(link_at(&drawn, &[], 250.0, 250.0), Ok(Some(file)));
        assert_eq!(link_at(&drawn, &[], 50.0, 50.0), Ok(None));
        assert_eq!(
            link_at(&drawn, &[], 505.0, 5.0),
            Ok(Some(Link::Run(Run::Macro("M".to_owned()))))
        );
    }
}
