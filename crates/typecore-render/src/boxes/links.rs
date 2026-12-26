//! Where a press on a drawn page and the pointer coming onto it follow a link: every linked group
//! and glyph run of the drawing with the box it covers on the page, read off the display list the
//! way [`super::element_boxes`] reads the elements, so a viewer tests its pointer against the same
//! areas the PDF backend writes its link annotations over.

use std::sync::Arc;

use typecore_draw::{Affine, DisplayList, Item, Link, NodeKey, Rect};
use typecore_font::FontFace;
use typecore_text::outline::{MissingFace, covering, link_box};

use super::intersection;

/// The links of one group or glyph run and the box on the page (px from the top left) they
/// answer in.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkArea {
    pub area: Rect,
    /// Where a press goes.
    pub link: Option<Link>,
    /// Where the pointer coming onto the area goes.
    pub hover: Option<Link>,
    /// The keys of the elements it is drawn in, the outermost first.
    pub within: Vec<NodeKey>,
}

impl LinkArea {
    /// Whether the area holds the page point `(x, y)`.
    #[must_use]
    pub fn holds(&self, x: f64, y: f64) -> bool {
        let r = self.area;
        x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom()
    }
}

/// Every link of `list` with its area, in drawing order: a group before
/// the links drawn inside it. Glyph runs are outlined from `faces`
/// (`faces[i]` for the list's face `i`).
///
/// Of the areas that hold a point the one drawn last answers, so a linked run of text wins over a
/// link on the shape it is drawn in, as it is drawn over it.
///
/// # Errors
///
/// [`MissingFace`] for a glyph run whose face `faces` does not hold.
pub fn link_areas(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
) -> Result<Vec<LinkArea>, MissingFace> {
    let mut out = Vec::new();
    walk(&list.items, Affine::IDENTITY, faces, &[], &mut out)?;
    Ok(out)
}

fn walk(
    items: &[Item],
    at: Affine,
    faces: &[Arc<FontFace>],
    within: &[NodeKey],
    out: &mut Vec<LinkArea>,
) -> Result<(), MissingFace> {
    for item in items {
        match item {
            Item::Group(group) => {
                let inner = at.then(group.transform);
                let keyed: Vec<NodeKey>;
                let within = match &group.key {
                    Some(key) => {
                        keyed = within.iter().chain([key]).cloned().collect();
                        keyed.as_slice()
                    }
                    None => within,
                };
                if group.link.is_some() || group.hover.is_some() {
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
                            link: group.link.clone(),
                            hover: group.hover.clone(),
                            within: within.to_vec(),
                        });
                    }
                }
                walk(&group.items, inner, faces, within, out)?;
            }
            Item::Glyphs(run) if run.link.is_some() || run.hover.is_some() => {
                let index = run.face().index();
                let face = faces.get(index).ok_or(MissingFace(index))?;
                if let Some(rect) = link_box(run, face) {
                    out.push(LinkArea {
                        area: at.covering(rect),
                        link: run.link.clone(),
                        hover: run.hover.clone(),
                        within: within.to_vec(),
                    });
                }
            }
            Item::Glyphs(_) | Item::Path(_) | Item::Picture(_) | Item::Warp(_) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{Fill, FillRule, Group, Jump, Paint, Path, PathItem, Run};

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

    /// The link a press at `(x, y)` follows.
    fn link_at(areas: &[LinkArea], x: f64, y: f64) -> Option<Link> {
        let holds = |a: &&LinkArea| a.link.is_some() && a.holds(x, y);
        areas.iter().rev().find(holds)?.link.clone()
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
        assert_eq!(link_at(&areas, 105.0, 105.0), Some(next));
        assert_eq!(link_at(&areas, 250.0, 250.0), Some(file));
        assert_eq!(link_at(&areas, 50.0, 50.0), None);
        assert_eq!(
            link_at(&areas, 505.0, 5.0),
            Some(Link::Run(Run::Macro("M".to_owned())))
        );
    }

    #[test]
    fn a_link_for_the_pointer_is_an_area_of_its_own_with_the_elements_it_stands_in() {
        let next = Link::Internal(Jump::Next);
        let key = |k: &str| NodeKey::new(k).expect("a key");
        let mut inner = Group::new(vec![square(0.0, 0.0, 10.0)]);
        inner.key = Some(key("slide/1.0"));
        inner.hover = Some(next.clone());
        let mut outer = Group::new(vec![Item::Group(inner)]);
        outer.key = Some(key("slide/1"));
        let areas = link_areas(&list(vec![Item::Group(outer)]), &[]).expect("no text");
        assert_eq!(
            areas,
            [LinkArea {
                area: Rect::new(0.0, 0.0, 10.0, 10.0),
                link: None,
                hover: Some(next),
                within: vec![key("slide/1"), key("slide/1.0")],
            }]
        );
        assert!(areas[0].holds(10.0, 10.0));
        assert!(!areas[0].holds(10.5, 10.0));
    }
}
