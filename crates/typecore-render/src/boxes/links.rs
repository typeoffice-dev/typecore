//! Where a press on a drawn page and the pointer coming onto it follow a link: every linked group
//! and glyph run of the drawing with the box it covers on the page, read off the display list the
//! way [`super::element_boxes`] reads the elements. A viewer tests its pointer against the
//! geometry recorded of the linked element, and against the box where there is none.

use std::iter;
use std::slice;
use std::sync::Arc;

use typecore_draw::{Affine, DisplayList, Item, Link, NodeKey, Point, Rect};
use typecore_font::FontFace;
use typecore_text::outline::{MissingFace, covering, link_box};

use super::edit::{ElementGeometry, HitRule};
use super::intersection;

/// The most points of outlines gone through to find what one place of the pointer is on. Past
/// it a link answers over its box: the groups a deck draws inside one another, each with a link
/// and each moved by an effect of its own, would have every outline gone through once for each.
pub const POINTS_TESTED: usize = 1 << 22;

/// The links of one group or glyph run and where on the page they answer.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkArea {
    /// The box covering what is drawn with the link, px from the page's top left; `None` where
    /// nothing is, as of a shape without a fill, a line and words.
    pub area: Option<Rect>,
    /// Where a press goes.
    pub link: Option<Link>,
    /// Where the pointer coming onto the area goes.
    pub hover: Option<Link>,
    /// The innermost element it is drawn in, one of [`LinkAreas::holders`].
    pub on: Option<usize>,
    /// Whether the link is of words, which answer over their box; one of an element answers on
    /// the element itself ([`LinkAreas::answering`]).
    pub words: bool,
}

impl LinkArea {
    /// Whether the box of the area holds the page point `(x, y)`.
    #[must_use]
    pub fn holds(&self, x: f64, y: f64) -> bool {
        self.area
            .is_some_and(|r| x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom())
    }
}

/// An element something with a link is drawn in.
#[derive(Clone, Debug, PartialEq)]
pub struct Holder {
    pub key: NodeKey,
    /// The one it is drawn in itself, which stands before it.
    pub outer: Option<usize>,
}

/// Every link of a drawing with its area, in drawing order: a group before the links drawn
/// inside it.
///
/// Of the areas that hold a point the one drawn last answers, so a linked run of text wins over a
/// link on the shape it is drawn in, as it is drawn over it.
#[derive(Clone, Debug, Default)]
pub struct LinkAreas {
    pub areas: Vec<LinkArea>,
    /// The elements the areas are drawn in. Each is held once, however many links are drawn in it.
    pub holders: Vec<Holder>,
    /// The drawing's elements by their keys.
    pub elements: ByKey,
}

impl LinkAreas {
    /// The links of `list`, whose elements are recorded as `elements`. Glyph runs are outlined
    /// from `faces` (`faces[i]` for the list's face `i`).
    ///
    /// # Errors
    ///
    /// [`MissingFace`] for a glyph run whose face `faces` does not hold.
    pub fn of(
        list: &DisplayList,
        faces: &[Arc<FontFace>],
        elements: &[ElementGeometry],
    ) -> Result<Self, MissingFace> {
        let mut out = Self {
            elements: ByKey::of(elements),
            ..Self::default()
        };
        out.walk(&list.items, Affine::IDENTITY, faces, None, false)?;
        Ok(out)
    }

    /// Adds the links of `items`, drawn in the space `at` maps to the page and in the element
    /// `within`. Answers the box covering them in their own space, as [`covering`] does, where a
    /// link they are drawn with asks for it (`covered`): each item is measured once, however many
    /// linked groups it stands in.
    fn walk(
        &mut self,
        items: &[Item],
        at: Affine,
        faces: &[Arc<FontFace>],
        within: Option<usize>,
        covered: bool,
    ) -> Result<Option<Rect>, MissingFace> {
        let mut all: Option<Rect> = None;
        for item in items {
            let rect = match item {
                Item::Group(group) => {
                    let inner = at.then(group.transform);
                    let (areas, holders) = (self.areas.len(), self.holders.len());
                    let on = match &group.key {
                        Some(key) => {
                            self.holders.push(Holder {
                                key: key.clone(),
                                outer: within,
                            });
                            Some(holders)
                        }
                        None => within,
                    };
                    let linked = group.link.is_some() || group.hover.is_some();
                    if linked {
                        self.areas.push(LinkArea {
                            area: None,
                            link: group.link.clone(),
                            hover: group.hover.clone(),
                            on,
                            words: false,
                        });
                    }
                    let covered = (covered || linked) && group.filter.is_none();
                    let drawn = self.walk(&group.items, inner, faces, on, covered)?;
                    let drawn = match &group.filter {
                        Some(filter) => Some(filter.region()),
                        None => drawn,
                    };
                    if linked {
                        let seen = match (&group.clip, drawn) {
                            (Some(clip), Some(rect)) => {
                                intersection(rect, clip.path.control_bounds())
                            }
                            (_, drawn) => drawn,
                        };
                        self.areas[areas].area = seen.map(|rect| inner.covering(rect));
                    }
                    if self.areas.len() == areas {
                        self.holders.truncate(holders);
                    }
                    drawn.map(|rect| group.transform.covering(rect))
                }
                Item::Glyphs(run) if run.link.is_some() || run.hover.is_some() => {
                    let index = run.face().index();
                    let face = faces.get(index).ok_or(MissingFace(index))?;
                    if let Some(rect) = link_box(run, face) {
                        self.areas.push(LinkArea {
                            area: Some(at.covering(rect)),
                            link: run.link.clone(),
                            hover: run.hover.clone(),
                            on: within,
                            words: true,
                        });
                    }
                    match covered {
                        true => covering(slice::from_ref(item), faces)?,
                        false => None,
                    }
                }
                Item::Glyphs(_) | Item::Path(_) | Item::Picture(_) | Item::Warp(_) if covered => {
                    covering(slice::from_ref(item), faces)?
                }
                Item::Glyphs(_) | Item::Path(_) | Item::Picture(_) | Item::Warp(_) => None,
            };
            if let Some(rect) = rect.filter(|_| covered) {
                all = Some(all.map_or(rect, |o| o.union(rect)));
            }
        }
        Ok(all)
    }

    /// Where the point `at` of the page is in the drawing each of [`Self::holders`] was recorded
    /// in. `back` takes a point through one group, given by its key, and answers `None` where
    /// the group is not shown. Each group is asked once.
    pub fn points(
        &self,
        at: (f64, f64),
        back: impl Fn(&str, (f64, f64)) -> Option<(f64, f64)>,
    ) -> Vec<Option<(f64, f64)>> {
        let mut out: Vec<Option<(f64, f64)>> = Vec::with_capacity(self.holders.len());
        for holder in &self.holders {
            let outside = holder.outer.map_or(Some(at), |o| out[o]);
            out.push(outside.and_then(|p| back(holder.key.as_str(), p)));
        }
        out
    }

    /// The areas that answer at the point `at` of the page under `rule`, with their places in
    /// [`Self::areas`], the one drawn last first. Words answer over their box; an element on
    /// itself ([`ByKey::on_element`]), whether it paints anything there or not; an element the
    /// drawing has no geometry of over its box. `elements` are the drawing's own and `points`
    /// what [`Self::points`] answers for `at`.
    pub fn answering<'a>(
        &'a self,
        elements: &'a [ElementGeometry],
        rule: &'a HitRule,
        at: (f64, f64),
        points: &'a [Option<(f64, f64)>],
    ) -> impl Iterator<Item = (usize, &'a LinkArea)> + 'a {
        let mut left = POINTS_TESTED;
        self.areas
            .iter()
            .enumerate()
            .rev()
            .filter(move |(_, area)| {
                let Some(at) = area.on.map_or(Some(at), |on| points[on]) else {
                    return false;
                };
                area.on
                    .filter(|_| !area.words)
                    .and_then(|on| {
                        let key = self.holders[on].key.as_str();
                        self.elements.on_element(elements, key, at, rule, &mut left)
                    })
                    .unwrap_or_else(|| area.holds(at.0, at.1))
            })
    }

    /// Whether what the area `inner` stands on is drawn in the element the area `outer` stands
    /// on, or is that element; every area is drawn in one that stands on none.
    #[must_use]
    pub fn is_within(&self, inner: usize, outer: usize) -> bool {
        let Some(wanted) = self.areas[outer].on else {
            return true;
        };
        iter::successors(self.areas[inner].on, |on| self.holders[*on].outer).any(|on| on == wanted)
    }
}

/// The recorded elements of a drawing in the order of their keys, so that an element and those
/// drawn inside it, whose keys begin with its own, stand together.
#[derive(Clone, Debug, Default)]
pub struct ByKey(Vec<usize>);

impl ByKey {
    #[must_use]
    pub fn of(elements: &[ElementGeometry]) -> Self {
        let mut order: Vec<usize> = (0..elements.len()).collect();
        order.sort_by(|a, b| elements[*a].key.cmp(&elements[*b].key));
        Self(order)
    }

    /// The elements from `key` on, each with its place among `elements`, the drawing's own.
    fn from<'a>(
        &'a self,
        elements: &'a [ElementGeometry],
        key: &str,
    ) -> impl Iterator<Item = (usize, &'a ElementGeometry)> + 'a {
        let before = |i: &usize| elements.get(*i).is_some_and(|e| e.key.as_str() < key);
        self.0[self.0.partition_point(before)..]
            .iter()
            .filter_map(|i| Some((*i, elements.get(*i)?)))
    }

    /// The place of the element `key` among `elements`, in drawing order.
    #[must_use]
    pub fn place(&self, elements: &[ElementGeometry], key: &str) -> Option<usize> {
        let (at, element) = self.from(elements, key).next()?;
        (element.key == key).then_some(at)
    }

    /// Whether the page point `(x, y)` is on the element `key` under `rule`: inside its outline or
    /// on its line, so not in the corners around an ellipse, and for a group on one of its elements
    /// and not in the gaps between them; `None` when `elements` hold no geometry of it, and when
    /// its outlines have more points than are `left` to go through.
    pub fn on_element(
        &self,
        elements: &[ElementGeometry],
        key: &str,
        (x, y): (f64, f64),
        rule: &HitRule,
        left: &mut usize,
    ) -> Option<bool> {
        // Of what may follow the key only `.` names an element inside it, and what sorts after it
        // ends them: `s/1` comes before `s/1.0`, and `s/10` after both.
        let mut parts = self
            .from(elements, key)
            .map_while(|(_, e)| Some((e, e.key.strip_prefix(key)?.bytes().next())))
            .take_while(|(_, next)| next.is_none_or(|next| next <= b'.'))
            .filter(|(_, next)| next.is_none_or(|next| next == b'.'))
            .peekable();
        parts.peek()?;
        for (element, _) in parts {
            *left = left.checked_sub(element.points())?;
            if element.hit(Point::new(x, y), rule).is_some() {
                return Some(true);
            }
        }
        Some(false)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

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
        let file = Link::File("report.xlsx".into());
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
                Link::Run(Run::Macro("M".into())),
            ),
        ]);
        let areas = LinkAreas::of(&drawn, &[], &[]).expect("no text").areas;
        assert_eq!(areas.len(), 3);
        assert_eq!(areas[1].area, Some(Rect::new(100.0, 100.0, 10.0, 10.0)));
        // The inner link is drawn over the outer one.
        assert_eq!(link_at(&areas, 105.0, 105.0), Some(next));
        assert_eq!(link_at(&areas, 250.0, 250.0), Some(file));
        assert_eq!(link_at(&areas, 50.0, 50.0), None);
        assert_eq!(
            link_at(&areas, 505.0, 5.0),
            Some(Link::Run(Run::Macro("M".into())))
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
        let drawn = list(vec![Item::Group(outer)]);
        let found = LinkAreas::of(&drawn, &[], &[]).expect("no text");
        assert_eq!(
            found.areas,
            [LinkArea {
                area: Some(Rect::new(0.0, 0.0, 10.0, 10.0)),
                link: None,
                hover: Some(next),
                on: Some(1),
                words: false,
            }]
        );
        let holder = |k: &str, outer| Holder { key: key(k), outer };
        assert_eq!(
            found.holders,
            [holder("slide/1", None), holder("slide/1.0", Some(0))]
        );
        assert!(found.areas[0].holds(10.0, 10.0));
        assert!(!found.areas[0].holds(10.5, 10.0));
    }

    #[test]
    fn many_links_deep_in_linked_groups_hold_and_ask_each_group_once() {
        const DEEP: usize = 200;
        let next = Link::Internal(Jump::Next);
        let mut items: Vec<Item> = (0..1_000)
            .map(|i| linked(vec![square(f64::from(i % 40), 0.0, 1.0)], next.clone()))
            .collect();
        for depth in (0..DEEP).rev() {
            let mut group = Group::new(items);
            group.key = Some(NodeKey::new(format!("s/{depth}")).expect("a key"));
            group.transform = Affine::rotate(1.0, 5.0, 5.0);
            group.link = Some(next.clone());
            // A group beside it that holds no link is no holder.
            let mut beside = Group::new(vec![square(0.0, 0.0, 0.5)]);
            beside.key = Some(NodeKey::new(format!("b/{depth}")).expect("a key"));
            items = vec![Item::Group(group), Item::Group(beside)];
        }
        let Item::Group(outermost) = &items[0] else {
            panic!("the outermost group");
        };
        let covered = covering(&outermost.items, &[])
            .expect("no text")
            .expect("something drawn");
        let covered = outermost.transform.covering(covered);
        let found = LinkAreas::of(&list(items), &[], &[]).expect("no text");
        assert_eq!((found.areas.len(), found.holders.len()), (1_200, DEEP));
        assert_eq!(found.areas[0].area, Some(covered));

        let asked = Cell::new(0);
        let points = found.points((0.0, 0.0), |_, (x, y)| {
            asked.set(asked.get() + 1);
            Some((x + 1.0, y))
        });
        assert_eq!(asked.get(), DEEP);
        assert_eq!(points[DEEP - 1], Some((DEEP as f64, 0.0)));
        // What stands in a group that is not shown is not shown.
        let hidden = |key: &str, at| (key != "s/7").then_some(at);
        let shown = found.points((0.0, 0.0), hidden);
        assert!(shown[6].is_some() && shown[7..].iter().all(Option::is_none));

        assert!(found.is_within(1_199, 0) && !found.is_within(0, 1_199));
    }
}
