//! Two drawings drawn as one: the items of one list moved into another, each face and image
//! they name added to the other list's tables and renamed, at every depth (groups, masks,
//! patterns, a filter's image primitives). A slide show draws two slides as one this way, and
//! an element drawn alone is put into its slide's drawing ([`put_element`]), and what stands in
//! for elements of a page is drawn in their place ([`put_instead`]).
//!
//! A list names its faces and images by its own table indices, so items cannot move between
//! lists as they are. A face is added by its [`FaceRef`](typecore_draw::FaceRef); where the
//! receiving list already holds a face of the same name, the receiving list's face draws both,
//! which for two slides of one deck resolved by one font chain is the same face.

use std::collections::BTreeMap;
use std::fmt;
use std::mem;
use std::sync::Arc;

use typecore_draw::{
    Affine, DisplayList, DrawError, FaceId, Fill, Filter, GlyphRun, Group, ImageId, Item, NodeKey,
    Paint, Pattern, Picture, Primitive, Stroke,
};
use typecore_font::FontFace;

use crate::renderer::Rendered;

/// Why one list's items cannot be moved into another.
#[derive(Clone, Debug, PartialEq)]
pub enum MergeError {
    /// A moved item was refused by the display list.
    Draw(DrawError),
    /// The receiving list would name more faces or images than a display list holds.
    TooManyEntries,
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Draw(e) => write!(f, "a moved item was refused: {e}"),
            Self::TooManyEntries => write!(
                f,
                "the drawing names more faces or images than a display list holds"
            ),
        }
    }
}

impl std::error::Error for MergeError {}

impl From<DrawError> for MergeError {
    fn from(e: DrawError) -> Self {
        Self::Draw(e)
    }
}

/// `items` with every group keyed as an entry of `drawn` replaced by the items that entry
/// holds, at any depth, each entry used once: an element drawn again put where its group
/// stands.
pub fn replaced(items: Vec<Item>, drawn: &mut BTreeMap<String, Vec<Item>>) -> Vec<Item> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Item::Group(mut group) = item else {
            out.push(item);
            continue;
        };
        if let Some(items) = group.key.as_ref().and_then(|k| drawn.remove(k.as_str())) {
            out.extend(items);
            continue;
        }
        group.items = replaced(group.items, drawn);
        out.push(Item::Group(group));
    }
    out
}

/// `into`, a slide drawn, with the element `key` as `drawn` draws it (the element's drawing on
/// its own): `drawn`'s items put where the element's group stands, at any
/// depth, its faces and images added to `into`'s tables, and what `into` records of the element
/// (where its words stand, its edit geometry, what was left out or approximated) taken from
/// `drawn`. Answers whether the slide holds the element; `into` is unchanged when it does not.
///
/// The work is a walk over the slide's items and records, never more than the one slide.
///
/// # Errors
///
/// [`MergeError`] when `drawn`'s items cannot move into `into`.
pub fn put_element(into: &mut Rendered, drawn: &Rendered, key: &str) -> Result<bool, MergeError> {
    if !holds_group(&into.list.items, key) {
        return Ok(false);
    }
    let mut faces = mem::take(into.faces.faces_mut());
    let items = absorb(
        &mut into.list,
        &mut faces,
        &drawn.list,
        drawn.faces.as_slice(),
        None,
    );
    *into.faces.faces_mut() = faces;
    let mut put = BTreeMap::from([(key.to_owned(), items?)]);
    into.list.items = replaced(mem::take(&mut into.list.items), &mut put);
    into.list.validate()?;
    let own = |k: &str| k == key || k.strip_prefix(key).is_some_and(|r| r.starts_with('.'));
    swap_records(&mut into.text, &drawn.text, |t| own(&t.key));
    swap_records(&mut into.item_breaks, &drawn.item_breaks, |b| own(&b.key));
    swap_records(&mut into.elements, &drawn.elements, |e| own(&e.key));
    swap_records(&mut into.not_drawn, &drawn.not_drawn, |n| own(&n.key));
    swap_records(&mut into.approximated, &drawn.approximated, |a| own(&a.key));
    swap_records(&mut into.undrawn, &drawn.undrawn, |u| own(&u.key));
    Ok(true)
}

/// The prefix of the keys of what [`put_instead`] draws: the drawing it takes them from is of
/// another page, whose keys may read as this page's.
const INSTEAD: &str = "instead/";

/// Whether `item`, an item of a page's own list, is one of its elements, each drawn in a group
/// keyed as it: the items under them are the ground the page is drawn on.
#[must_use]
pub fn is_element(item: &Item) -> bool {
    matches!(item, Item::Group(group) if group.key.is_some())
}

/// `into`, a page drawn, with the elements `keys` drawn as `drawn` draws its own instead: the
/// elements of `drawn` ([`is_element`]), in the page's coordinates, put where the first of
/// `keys` stands, at any depth, and the others taken out. What `into` records of the elements
/// stays as it was, so everything read of the page still answers for them. Answers whether the
/// page holds one of them; `into` is unchanged when it holds none.
///
/// The work is a walk over the page's items, never more than the one page.
///
/// # Errors
///
/// [`MergeError`] when `drawn`'s items cannot move into `into`.
pub fn put_instead(
    into: &mut Rendered,
    drawn: &Rendered,
    keys: &[&str],
) -> Result<bool, MergeError> {
    if !keys.iter().any(|key| holds_group(&into.list.items, key)) {
        return Ok(false);
    }
    let mut faces = mem::take(into.faces.faces_mut());
    let items = absorb(
        &mut into.list,
        &mut faces,
        &drawn.list,
        drawn.faces.as_slice(),
        Some(INSTEAD),
    );
    *into.faces.faces_mut() = faces;
    let mut put = Some(items?.into_iter().filter(is_element).collect());
    let page = mem::take(&mut into.list.items);
    into.list.items = instead(page, keys, &mut put, Affine::IDENTITY);
    into.list.validate()?;
    Ok(true)
}

/// `items` with every group keyed as one of `keys` taken out, at any depth, and `put` in the
/// place of the first; `at` maps the items' space to the page's, which `put` is drawn in.
fn instead(items: Vec<Item>, keys: &[&str], put: &mut Option<Vec<Item>>, at: Affine) -> Vec<Item> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Item::Group(mut group) = item else {
            out.push(item);
            continue;
        };
        let taken = |key: &NodeKey| keys.contains(&key.as_str());
        if !group.key.as_ref().is_some_and(taken) {
            group.items = instead(group.items, keys, put, at.then(group.transform));
            out.push(Item::Group(group));
            continue;
        }
        // A group that flattens what it holds draws nothing: what stands in waits for the next
        // of the elements.
        let Some(back) = at.inverse() else {
            continue;
        };
        let Some(items) = put.take() else {
            continue;
        };
        if at == Affine::IDENTITY {
            out.extend(items);
        } else {
            let mut own = Group::new(items);
            own.transform = back;
            out.push(Item::Group(own));
        }
    }
    out
}

/// Whether `items` hold a group keyed `key`, at any depth.
fn holds_group(items: &[Item], key: &str) -> bool {
    items.iter().any(|item| match item {
        Item::Group(g) => {
            g.key.as_ref().is_some_and(|k| k.as_str() == key) || holds_group(&g.items, key)
        }
        _ => false,
    })
}

/// `records` with those `own` picks replaced by `with`, where the first of them stood (at the
/// end where none did).
fn swap_records<T: Clone>(records: &mut Vec<T>, with: &[T], own: impl Fn(&T) -> bool) {
    let at = records.iter().position(&own).unwrap_or(records.len());
    records.retain(|r| !own(r));
    let at = at.min(records.len());
    records.splice(at..at, with.iter().cloned());
}

/// The renaming of one list's faces and images into another's.
struct Names {
    faces: BTreeMap<FaceId, FaceId>,
    images: BTreeMap<ImageId, ImageId>,
    /// What the moved groups' keys are prefixed with: the outgoing slide of a transition
    /// shares its master's and layout's element keys with the incoming one, and a list holds
    /// a key once; a prefixed key still names its element, for a per-node cache.
    prefix: Option<&'static str>,
}

/// `from`'s items made into items of `into`: its faces and images added to `into`'s tables
/// (and `from_faces` to `into_faces`, index for index), the items renamed. With `prefix` each
/// moved group's key is prefixed with it.
pub fn absorb(
    into: &mut DisplayList,
    into_faces: &mut Vec<Arc<FontFace>>,
    from: &DisplayList,
    from_faces: &[Arc<FontFace>],
    prefix: Option<&'static str>,
) -> Result<Vec<Item>, MergeError> {
    let mut names = Names {
        faces: BTreeMap::new(),
        images: BTreeMap::new(),
        prefix,
    };
    // The ids the items name, by table index: ids come only from a list's own tables.
    let mut face_ids = BTreeMap::new();
    let mut image_ids = BTreeMap::new();
    for item in &from.items {
        item.visit(&mut |i| {
            match i {
                Item::Glyphs(run) => {
                    face_ids.insert(run.face().index(), run.face());
                }
                Item::Picture(p) => {
                    image_ids.insert(p.image().index(), p.image());
                }
                Item::Path(_) | Item::Group(_) | Item::Warp(_) => {}
            }
            Ok(())
        })?;
    }
    for (index, face) in from.faces().iter().enumerate() {
        let Some(new) = into.add_face(face.clone()) else {
            return Err(MergeError::TooManyEntries);
        };
        if new.index() == into_faces.len()
            && let Some(f) = from_faces.get(index)
        {
            into_faces.push(f.clone());
        }
        if let Some(old) = face_ids.get(&index) {
            names.faces.insert(*old, new);
        }
    }
    for (index, image) in from.images().iter().enumerate() {
        if let Some(old) = image_ids.get(&index) {
            let Some(new) = into.add_image(image.clone()) else {
                return Err(MergeError::TooManyEntries);
            };
            names.images.insert(*old, new);
        }
    }
    from.items.iter().map(|i| names.item(i)).collect()
}

impl Names {
    fn item(&self, item: &Item) -> Result<Item, MergeError> {
        Ok(match item {
            Item::Path(p) => {
                let mut p = p.clone();
                p.fill = p.fill.as_ref().map(|f| self.fill(f)).transpose()?;
                p.stroke = p.stroke.as_ref().map(|s| self.stroke(s)).transpose()?;
                Item::Path(p)
            }
            Item::Glyphs(run) => {
                let face = self.faces.get(&run.face()).copied().unwrap_or(run.face());
                let mut new = GlyphRun::new(
                    face,
                    run.size(),
                    run.origin(),
                    run.text().to_owned(),
                    run.glyphs().to_vec(),
                )?;
                new.fill = run.fill.as_ref().map(|f| self.fill(f)).transpose()?;
                new.stroke = run.stroke.as_ref().map(|s| self.stroke(s)).transpose()?;
                new.link = run.link.clone();
                new.hover = run.hover.clone();
                new.text_layer = run.text_layer;
                Item::Glyphs(new)
            }
            Item::Picture(picture) => {
                let image = self
                    .images
                    .get(&picture.image())
                    .copied()
                    .unwrap_or(picture.image());
                let mut new = Picture::new(image, picture.dest(), picture.source())?;
                new.opacity = picture.opacity;
                Item::Picture(new)
            }
            Item::Warp(w) => {
                let mut w = w.clone();
                if let Item::Group(source) = self.item(&Item::Group(w.source().clone()))? {
                    *w.source_mut() = source;
                }
                Item::Warp(w)
            }
            Item::Group(g) => {
                let items = g.items.iter().map(|i| self.item(i));
                let mut g = g.drawing(items.collect::<Result<_, _>>()?);
                if let Some(mask) = g.mask.as_mut() {
                    mask.items = mask
                        .items
                        .iter()
                        .map(|i| self.item(i))
                        .collect::<Result<_, _>>()?;
                }
                if let Some(filter) = g.filter.as_deref()
                    && filter
                        .primitives()
                        .iter()
                        .any(|p| matches!(p, Primitive::Image { .. }))
                {
                    g.filter = Some(Box::new(self.filter(filter)?));
                }
                if let (Some(prefix), Some(key)) = (self.prefix, g.key.as_ref()) {
                    g.key = Some(NodeKey::new(format!("{prefix}{}", key.as_str()))?);
                }
                Item::Group(g)
            }
        })
    }

    fn paint(&self, paint: &Paint) -> Result<Paint, MergeError> {
        Ok(match paint {
            Paint::Pattern(p) => {
                let items = p
                    .items
                    .iter()
                    .map(|i| self.item(i))
                    .collect::<Result<_, _>>()?;
                Paint::Pattern(Box::new(Pattern::new(p.tile(), p.transform, items)?))
            }
            other => other.clone(),
        })
    }

    fn fill(&self, fill: &Fill) -> Result<Fill, MergeError> {
        Ok(Fill {
            paint: self.paint(&fill.paint)?,
            rule: fill.rule,
        })
    }

    fn stroke(&self, stroke: &Stroke) -> Result<Stroke, MergeError> {
        let mut s = stroke.clone();
        s.paint = self.paint(&stroke.paint)?;
        Ok(s)
    }

    fn filter(&self, filter: &Filter) -> Result<Filter, MergeError> {
        let primitives = filter
            .primitives()
            .iter()
            .map(|p| match p {
                Primitive::Image { items } => Ok(Primitive::Image {
                    items: items
                        .iter()
                        .map(|i| self.item(i))
                        .collect::<Result<_, _>>()?,
                }),
                other => Ok(other.clone()),
            })
            .collect::<Result<Vec<_>, MergeError>>()?;
        let count = primitives.len();
        let subregions = (0..count).map(|i| filter.subregion(i)).collect();
        let spaces = (0..count).map(|i| Some(filter.space_of(i))).collect();
        Ok(Filter::new(filter.region(), primitives)?
            .with_subregions(subregions)?
            .with_primitive_spaces(spaces)?
            .with_space(filter.space())
            .with_kind(filter.kind()))
    }
}

/// `items` with each keyed group's key prefixed with `prefix`, at any depth: a copy of a
/// drawing placed beside the drawing itself, whose keys a list holds once.
pub fn prefixed(items: &[Item], prefix: &str) -> Result<Vec<Item>, DrawError> {
    items
        .iter()
        .map(|item| match item {
            Item::Group(g) => {
                let mut g = g.drawing(prefixed(&g.items, prefix)?);
                if let Some(key) = g.key.as_ref() {
                    g.key = Some(NodeKey::new(format!("{prefix}{}", key.as_str()))?);
                }
                Ok(Item::Group(g))
            }
            Item::Warp(w) => {
                let mut w = w.clone();
                if let Some(Item::Group(source)) =
                    prefixed(&[Item::Group(w.source().clone())], prefix)?.pop()
                {
                    *w.source_mut() = source;
                }
                Ok(Item::Warp(w))
            }
            other => Ok(other.clone()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{FillRule, Path, PathItem, Rect};
    use typecore_ooxml::MAX_NESTED;

    use super::*;
    use crate::text::Faces;

    // The bytes one test below reads are those of the whole process.
    #[global_allocator]
    static ALLOCATOR: typecore_alloc_count::Counting = typecore_alloc_count::Counting;

    /// A box of `side` px at `x`, the group keyed `key`.
    fn element(key: &str, x: f64, side: f64) -> Item {
        let mut group = Group::new(vec![Item::Path(PathItem::filled(
            Path::rect(Rect::new(x, 0.0, side, side)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 255))),
                rule: FillRule::NonZero,
            },
        ))]);
        group.key = Some(NodeKey::new(key).unwrap());
        Item::Group(group)
    }

    fn page(items: Vec<Item>) -> Rendered {
        let mut list = DisplayList::new(200.0, 100.0).unwrap();
        list.items = items;
        Rendered {
            list,
            faces: Faces::default(),
            not_drawn: Vec::new(),
            approximated: Vec::new(),
            undrawn: Vec::new(),
            text: Vec::new(),
            item_breaks: Vec::new(),
            elements: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        }
    }

    /// The keys of `items`, those of a group's own in brackets after it.
    fn keys(items: &[Item]) -> String {
        let of = |item: &Item| match item {
            Item::Group(g) => {
                let key = g.key.as_ref().map_or("-", NodeKey::as_str);
                match g.items.iter().any(|i| matches!(i, Item::Group(_))) {
                    true => format!("{key}[{}]", keys(&g.items)),
                    false => key.to_owned(),
                }
            }
            _ => "item".to_owned(),
        };
        items.iter().map(of).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_stands_in_is_drawn_where_the_first_element_stood_and_the_others_are_gone() {
        let mut into = page(vec![
            element("s/0", 0.0, 10.0),
            element("s/1", 20.0, 10.0),
            element("s/2", 40.0, 10.0),
            element("s/3", 60.0, 10.0),
        ]);
        // The drawing that stands in names its elements as this page does, and its ground, the
        // item under them, stands in for nothing.
        let Item::Group(ground) = element("ground", 0.0, 100.0) else {
            unreachable!("an element is a group");
        };
        let mut items = ground.items;
        items.extend([element("s/0", 20.0, 30.0), element("s/1", 60.0, 5.0)]);
        let drawn = page(items);
        assert!(put_instead(&mut into, &drawn, &["s/1", "s/3"]).unwrap());
        assert_eq!(keys(&into.list.items), "s/0 instead/s/0 instead/s/1 s/2");
        let before = into.list.items.clone();
        assert!(!put_instead(&mut into, &drawn, &["s/9"]).unwrap());
        assert_eq!(into.list.items, before, "the page holds no such element");
    }

    /// What `work` asks of the memory for one element inside `depth` groups.
    fn asked(depth: usize, work: impl Fn(&[Item])) -> usize {
        let many = Group::new(vec![element("s/0", 0.0, 10.0); 2_000]);
        let nested = (1..depth).fold(many, |inner, _| Group::new(vec![Item::Group(inner)]));
        let items = [Item::Group(nested)];
        let _held = typecore_alloc_count::measuring();
        let before = typecore_alloc_count::bytes_asked();
        work(&items);
        typecore_alloc_count::bytes_asked() - before
    }

    #[test]
    fn an_item_is_copied_once_however_many_groups_it_stands_in() {
        let moved = |items: &[Item]| {
            let from = page(items.to_vec()).list;
            let mut into = page(Vec::new()).list;
            absorb(&mut into, &mut Vec::new(), &from, &[], Some("from/")).expect("moved");
        };
        let (few, many) = (asked(2, moved), asked(MAX_NESTED, moved));
        assert!(many < 2 * few, "{few} {many}");
        let renamed = |items: &[Item]| {
            prefixed(items, "beside/").expect("renamed");
        };
        let (few, many) = (asked(2, renamed), asked(MAX_NESTED, renamed));
        assert!(many < 2 * few, "{few} {many}");
    }

    #[test]
    fn what_stands_in_inside_a_scaled_group_is_drawn_in_the_pages_own_space() {
        let mut holding = Group::new(vec![element("s/0.0", 10.0, 10.0)]);
        holding.key = Some(NodeKey::new("s/0").unwrap());
        holding.transform = Affine::scale(2.0, 2.0);
        let mut into = page(vec![Item::Group(holding)]);
        let drawn = page(vec![element("s/0", 20.0, 20.0)]);
        assert!(put_instead(&mut into, &drawn, &["s/0.0"]).unwrap());
        let Item::Group(outer) = &into.list.items[0] else {
            panic!("the group stays");
        };
        let Item::Group(back) = &outer.items[0] else {
            panic!("what stands in is in a group of its own");
        };
        assert_eq!(outer.transform.then(back.transform), Affine::IDENTITY);
        assert_eq!(keys(&back.items), "instead/s/0");
    }
}
