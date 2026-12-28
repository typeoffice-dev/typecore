//! The display list of one slide: its size, the faces and images its items
//! name, and the items, bottom first.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::error::{DrawError, positive};
use crate::geom::{Affine, Rect};
use crate::item::{Clip, Group, Item, visit_all};
use crate::node::{Link, NodeKey};
use crate::path::Path;
use crate::picture::{ImageData, ImageId};
use crate::style::{EdgeMode, FillRule};
use crate::text::{FaceId, FaceRef};

/// What one slide draws.
///
/// Faces and images are held once, in tables, and items name them by
/// [`FaceId`] and [`ImageId`]. Ids come only from [`DisplayList::add_face`]
/// and [`DisplayList::add_image`]; [`DisplayList::validate`] confirms every
/// id an item names, at any depth, is one of this list's, which an item
/// moved from another list may break.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayList {
    width: f64,
    height: f64,
    faces: Vec<FaceRef>,
    images: Vec<ImageData>,
    /// The items, bottom first.
    pub items: Vec<Item>,
}

impl DisplayList {
    /// An empty list for a slide `width` by `height` px.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotPositive`] or [`DrawError::NotFinite`] when a side is
    /// not a length above zero.
    pub fn new(width: f64, height: f64) -> Result<Self, DrawError> {
        positive(width, "a page's width")?;
        positive(height, "a page's height")?;
        Ok(Self {
            width,
            height,
            faces: Vec::new(),
            images: Vec::new(),
            items: Vec::new(),
        })
    }

    /// The slide's box, at the origin.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width, self.height)
    }

    /// Makes the page as wide and as tall as `box_`, a box at the page's corner, where it is
    /// smaller: words that run on past the page's foot have their room there.
    pub fn cover(&mut self, box_: Rect) {
        self.width = self.width.max(box_.right());
        self.height = self.height.max(box_.bottom());
    }

    /// The page laid on a sheet `width` by `height`: stretched whole over `at` and cut to itself,
    /// as a page is printed on paper. The faces and images stay the list's.
    ///
    /// # Errors
    ///
    /// As [`DisplayList::new`] for the sheet's sides, and as [`Path::rect`] for the page's own.
    pub fn on_sheet(self, width: f64, height: f64, at: Rect) -> Result<Self, DrawError> {
        positive(width, "a page's width")?;
        positive(height, "a page's height")?;
        let page = self.bounds();
        let mut drawn = Group::new(self.items);
        drawn.transform = Affine::translate(at.x, at.y).then(Affine::scale(
            at.width / page.width,
            at.height / page.height,
        ));
        drawn.clip = Some(Clip {
            path: Path::rect(page)?,
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        });
        Ok(Self {
            width,
            height,
            faces: self.faces,
            images: self.images,
            items: vec![Item::Group(drawn)],
        })
    }

    /// The id of `face`, adding it to the face table when it is not there
    /// yet; `None` past `u32::MAX` faces.
    pub fn add_face(&mut self, face: FaceRef) -> Option<FaceId> {
        if let Some(index) = self.faces.iter().position(|f| *f == face) {
            return FaceId::from_index(index);
        }
        let id = FaceId::from_index(self.faces.len())?;
        self.faces.push(face);
        Some(id)
    }

    /// The id of `image`, adding it to the image table when the same bytes
    /// are not there yet; `None` past `u32::MAX` images.
    pub fn add_image(&mut self, image: ImageData) -> Option<ImageId> {
        // An image drawn again shares its bytes, which finds it without going through them.
        let same = |i: &ImageData| {
            Arc::ptr_eq(&i.bytes, &image.bytes)
                && (i.format, i.width, i.height) == (image.format, image.width, image.height)
        };
        let known = self.images.iter().position(same);
        if let Some(index) = known.or_else(|| self.images.iter().position(|i| *i == image)) {
            return ImageId::from_index(index);
        }
        let id = ImageId::from_index(self.images.len())?;
        self.images.push(image);
        Some(id)
    }

    /// The face table.
    #[must_use]
    pub fn faces(&self) -> &[FaceRef] {
        &self.faces
    }

    /// The face `id` names; `None` when it is not this list's.
    #[must_use]
    pub fn face(&self, id: FaceId) -> Option<&FaceRef> {
        self.faces.get(id.index())
    }

    /// The image table.
    #[must_use]
    pub fn images(&self) -> &[ImageData] {
        &self.images
    }

    /// Every image of the table `with` answers for replaced by its answer, so every picture
    /// naming it draws the new one.
    pub fn replace_images(&mut self, mut with: impl FnMut(&ImageData) -> Option<ImageData>) {
        for slot in &mut self.images {
            if let Some(image) = with(slot) {
                *slot = image;
            }
        }
    }

    /// The image `id` names; `None` when it is not this list's.
    #[must_use]
    pub fn image(&self, id: ImageId) -> Option<&ImageData> {
        self.images.get(id.index())
    }

    /// `Ok` when every image of the table holds the pixels its size asks
    /// for, every item, at any depth, names a face and an image of this
    /// list, every picture's source lies inside its image, every path
    /// item and glyph run paints something, no two groups carry one node
    /// key, and no link names an empty URL.
    ///
    /// # Errors
    ///
    /// [`DrawError::UnknownFace`], [`DrawError::UnknownImage`],
    /// [`DrawError::SourceOutsideImage`], [`DrawError::PaintsNothing`],
    /// [`DrawError::DuplicateKey`] or [`DrawError::EmptyLink`] for the
    /// first item, depth first, that breaks a rule, after
    /// [`ImageData::check_pixels`]'s errors for the first image that does.
    pub fn validate(&self) -> Result<(), DrawError> {
        for image in &self.images {
            image.check_pixels()?;
        }
        let mut keys = BTreeSet::new();
        visit_all(&self.items, &mut |item| {
            self.check_item(item)?;
            check_identity(item, &mut keys)
        })
    }

    fn check_item(&self, item: &Item) -> Result<(), DrawError> {
        match item {
            Item::Path(p) if !p.paints_anything() => Err(DrawError::PaintsNothing),
            Item::Glyphs(run) if run.fill.is_none() && run.stroke.is_none() => {
                Err(DrawError::PaintsNothing)
            }
            Item::Glyphs(run) => match self.face(run.face()) {
                Some(_) => Ok(()),
                None => Err(DrawError::UnknownFace(run.face())),
            },
            Item::Picture(picture) => {
                let id = picture.image();
                let image = self.image(id).ok_or(DrawError::UnknownImage(id))?;
                let whole = Rect::new(0.0, 0.0, f64::from(image.width), f64::from(image.height));
                if whole.contains_rect(picture.source_in(image)) {
                    Ok(())
                } else {
                    Err(DrawError::SourceOutsideImage(id))
                }
            }
            Item::Path(_) | Item::Group(_) | Item::Warp(_) => Ok(()),
        }
    }
}

/// `Ok` when the item's links name a target and its key is not in `keys`,
/// which then holds it: a per-node cache and a hit test each need one
/// group per element.
fn check_identity(item: &Item, keys: &mut BTreeSet<NodeKey>) -> Result<(), DrawError> {
    let links = match item {
        Item::Glyphs(run) => [run.link.as_ref(), run.hover.as_ref()],
        Item::Group(group) => keyed(group, keys)?,
        Item::Warp(warp) => keyed(warp.source(), keys)?,
        Item::Path(_) | Item::Picture(_) => [None, None],
    };
    let empty = links.into_iter().flatten().any(|link| {
        matches!(link,
            Link::Url(url) | Link::File(url) | Link::Document { path: url, .. }
                if url.is_empty())
            || matches!(link, Link::Anchor(name) if name.is_empty())
    });
    match empty {
        true => Err(DrawError::EmptyLink),
        false => Ok(()),
    }
}

/// The group's links, once its key, if any, is in `keys` and was not before.
fn keyed<'g>(
    group: &'g Group,
    keys: &mut BTreeSet<NodeKey>,
) -> Result<[Option<&'g Link>; 2], DrawError> {
    // A key is a shared string, so holding it costs a count.
    if let Some(key) = &group.key
        && !keys.insert(key.clone())
    {
        return Err(DrawError::DuplicateKey(key.clone()));
    }
    Ok([group.link.as_ref(), group.hover.as_ref()])
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;
    use std::sync::Arc;

    use typecore_color::{ResolvedColor, Rgb};

    use super::*;
    use crate::geom::Point;
    use crate::item::{Group, PathItem};
    use crate::paint::Paint;
    use crate::picture::{Alpha, ImageFormat, Picture};
    use crate::style::Fill;
    use crate::text::GlyphRun;

    fn list() -> DisplayList {
        DisplayList::new(960.0, 540.0).expect("valid")
    }

    fn calibri() -> FaceRef {
        FaceRef {
            family: String::from("Calibri"),
            weight: 400,
            italic: false,
        }
    }

    fn png(width: u32, height: u32) -> ImageData {
        ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(vec![0x89, b'P', b'N', b'G']),
            width,
            height,
        }
    }

    fn black() -> Fill {
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            rule: FillRule::NonZero,
        }
    }

    fn run(face: FaceId) -> Item {
        let mut run = GlyphRun::new(
            face,
            12.0,
            Point::new(0.0, 12.0),
            String::from("a"),
            Vec::new(),
        )
        .expect("valid");
        run.fill = Some(black());
        Item::Glyphs(run)
    }

    /// A page of 960 by 540 on a sheet of 600 by 800 keeps its faces and pictures, and what stood
    /// at its corners stands at the corners of its place there.
    #[test]
    fn a_page_on_a_sheet_is_whole_at_its_place() {
        let mut page = list();
        page.add_face(calibri()).expect("a face");
        page.add_image(png(2, 2)).expect("a picture");
        let at = Rect::new(60.0, 100.0, 480.0, 270.0);
        let sheet = page.on_sheet(600.0, 800.0, at).expect("a sheet");
        assert_eq!(sheet.bounds(), Rect::new(0.0, 0.0, 600.0, 800.0));
        assert_eq!((sheet.faces().len(), sheet.images().len()), (1, 1));
        let [Item::Group(group)] = sheet.items.as_slice() else {
            panic!("one group: {:?}", sheet.items);
        };
        let placed = |x, y| group.transform.apply(Point::new(x, y));
        assert_eq!(placed(0.0, 0.0), Point::new(60.0, 100.0));
        assert_eq!(placed(960.0, 540.0), Point::new(540.0, 370.0));
        assert!(group.clip.is_some(), "cut to the page");
    }

    #[test]
    fn a_page_grows_to_cover_what_runs_on_past_its_foot_and_never_shrinks() {
        let mut page = list();
        page.cover(Rect::new(0.0, 0.0, 960.0, 700.0));
        assert_eq!(page.bounds(), Rect::new(0.0, 0.0, 960.0, 700.0));
        page.cover(Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!(page.bounds(), Rect::new(0.0, 0.0, 960.0, 700.0));
    }

    #[test]
    fn a_slide_has_two_sides_above_zero() {
        assert!(DisplayList::new(0.0, 540.0).is_err());
        assert!(DisplayList::new(960.0, f64::NAN).is_err());
        assert_eq!(list().bounds(), Rect::new(0.0, 0.0, 960.0, 540.0));
    }

    #[test]
    fn the_same_face_or_image_is_held_once() {
        let mut list = list();
        let a = list.add_face(calibri());
        let b = list.add_face(calibri());
        assert_eq!(a, b);
        assert_eq!(list.faces().len(), 1);
        let bold = list.add_face(FaceRef {
            weight: 700,
            ..calibri()
        });
        assert_ne!(a, bold);
        assert_eq!(list.add_image(png(4, 4)), list.add_image(png(4, 4)));
        assert_eq!(list.images().len(), 1);
    }

    #[test]
    fn a_face_from_another_list_is_found_even_inside_a_group() {
        let mut other = list();
        other.add_face(calibri());
        let foreign = other
            .add_face(FaceRef {
                family: String::from("Arial"),
                ..calibri()
            })
            .expect("an id");
        let mut list = list();
        list.items.push(Item::Group(Group::new(vec![run(foreign)])));
        assert_eq!(list.validate(), Err(DrawError::UnknownFace(foreign)));
        let own = list.add_face(calibri()).expect("an id");
        list.items = vec![Item::Group(Group::new(vec![run(own)]))];
        assert_eq!(list.validate(), Ok(()));
    }

    #[test]
    fn a_picture_names_an_image_of_the_list_and_crops_inside_it() {
        let mut list = list();
        let id = list.add_image(png(40, 30)).expect("an id");
        let dest = Rect::new(0.0, 0.0, 10.0, 10.0);
        list.items = vec![Item::Picture(
            Picture::new(id, dest, Some(Rect::new(10.0, 10.0, 30.0, 20.0))).expect("valid"),
        )];
        assert_eq!(list.validate(), Ok(()));
        list.items = vec![Item::Picture(
            Picture::new(id, dest, Some(Rect::new(10.0, 10.0, 31.0, 20.0))).expect("valid"),
        )];
        assert_eq!(list.validate(), Err(DrawError::SourceOutsideImage(id)));
        let mut other = DisplayList::new(10.0, 10.0).expect("valid");
        other.add_image(png(1, 1));
        let foreign = other.add_image(png(2, 2)).expect("an id");
        list.items = vec![Item::Picture(
            Picture::new(foreign, dest, None).expect("valid"),
        )];
        assert_eq!(list.validate(), Err(DrawError::UnknownImage(foreign)));
    }

    #[test]
    fn every_image_of_the_table_holds_its_pixels() {
        let mut list = list();
        // Fields set directly, past the checking constructor: one pixel
        // short of a 2 by 2 image.
        list.add_image(ImageData {
            format: ImageFormat::Rgba8(Alpha::Straight),
            bytes: Arc::from(vec![0_u8; 12]),
            width: 2,
            height: 2,
        });
        assert_eq!(
            list.validate(),
            Err(DrawError::PixelCount {
                expected: 16,
                found: 12
            })
        );
    }

    #[test]
    fn a_path_that_paints_nothing_is_refused() {
        let square = Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)).expect("valid");
        let mut list = list();
        list.items = vec![Item::Path(PathItem {
            path: square.clone(),
            fill: None,
            stroke: None,
            stroke_first: false,
            edges: EdgeMode::Smooth,
            frame: None,
            growth: None,
        })];
        assert_eq!(list.validate(), Err(DrawError::PaintsNothing));
        list.items = vec![Item::Path(PathItem::filled(square, black()))];
        assert_eq!(list.validate(), Ok(()));
    }

    #[test]
    fn a_node_key_names_one_group_of_the_list_at_any_depth() {
        let key = || NodeKey::new("slides/cover.tsx#0.1").expect("valid");
        let keyed = |items: Vec<Item>| {
            let mut group = Group::new(items);
            group.key = Some(key());
            Item::Group(group)
        };
        let square = Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)).expect("valid");
        let leaf = || Item::Path(PathItem::filled(square.clone(), black()));
        let mut list = list();
        // A shadow cloned from its shape's body, the body's key kept, inside
        // the shape's own group.
        list.items = vec![keyed(vec![keyed(vec![leaf()]), leaf()])];
        assert_eq!(list.validate(), Err(DrawError::DuplicateKey(key())));
        list.items = vec![keyed(vec![Item::Group(Group::new(vec![leaf()])), leaf()])];
        assert_eq!(list.validate(), Ok(()));
        // Two sibling elements with distinct keys.
        let mut other = Group::new(vec![leaf()]);
        other.key = Some(NodeKey::new("slides/cover.tsx#0.2").expect("valid"));
        list.items.push(Item::Group(other));
        assert_eq!(list.validate(), Ok(()));
    }

    #[test]
    fn a_link_names_a_target_on_a_group_and_on_a_glyph_run() {
        let mut list = list();
        let face = list.add_face(calibri()).expect("an id");
        let Item::Glyphs(mut linked) = run(face) else {
            unreachable!("run() makes a glyph run")
        };
        linked.link = Some(Link::Url("".into()));
        list.items = vec![Item::Glyphs(linked.clone())];
        assert_eq!(list.validate(), Err(DrawError::EmptyLink));
        linked.link = Some(Link::Url("https://example.com".into()));
        list.items = vec![Item::Glyphs(linked)];
        assert_eq!(list.validate(), Ok(()));
        let mut group = Group::new(vec![run(face)]);
        group.link = Some(Link::Url("".into()));
        list.items = vec![Item::Group(group.clone())];
        assert_eq!(list.validate(), Err(DrawError::EmptyLink));
        group.link = Some(Link::Anchor("".into()));
        list.items = vec![Item::Group(group.clone())];
        assert_eq!(list.validate(), Err(DrawError::EmptyLink));
        group.link = Some(Link::Internal(crate::node::Jump::Part(
            NonZeroU32::new(3).expect("non-zero"),
        )));
        list.items = vec![Item::Group(group)];
        assert_eq!(list.validate(), Ok(()));
    }

    #[test]
    fn a_glyph_run_that_paints_nothing_is_refused() {
        let mut list = list();
        let face = list.add_face(calibri()).expect("an id");
        let Item::Glyphs(mut bare) = run(face) else {
            unreachable!("run() makes a glyph run")
        };
        bare.fill = None;
        list.items = vec![Item::Glyphs(bare)];
        assert_eq!(list.validate(), Err(DrawError::PaintsNothing));
        list.items = vec![run(face)];
        assert_eq!(list.validate(), Ok(()));
    }
}
