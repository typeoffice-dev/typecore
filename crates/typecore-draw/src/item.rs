//! The items of a display list: paths, glyph runs, pictures and the groups
//! that place, clip, mask, filter and fade them.
//!
//! A group holds its own items. A drawing SlideGlance 1 wrote once and
//! referenced twice (a shape body and its shadow copy, SVG's `<use>`) is
//! two subtrees here: `typeslides-render` clones the body into the
//! shadow's group, so no backend resolves references.

use std::fmt;

use crate::error::{DrawError, Opacity};
use crate::filter::{Filter, Primitive};
use crate::geom::{Affine, Rect};
use crate::node::{Link, NodeKey};
use crate::paint::Paint;
use crate::path::Path;
use crate::picture::Picture;
use crate::style::{EdgeMode, Fill, FillRule, Stroke};
use crate::text::GlyphRun;
use crate::warp::Warp;

/// One thing a display list draws.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A filled or stroked path.
    Path(PathItem),
    /// Glyphs on a baseline.
    Glyphs(GlyphRun),
    /// An image in a rectangle.
    Picture(Picture),
    /// Items placed, clipped, masked, filtered and faded together.
    Group(Group),
    /// A group laid onto the plane a triangle at a time ([`crate::warp`]).
    Warp(Warp),
}

/// A path with its fill and stroke.
///
/// A path item with neither draws nothing; the display list's `validate`
/// refuses one, so render drops it rather than emitting it.
#[derive(Clone, Debug, PartialEq)]
pub struct PathItem {
    /// The outline.
    pub path: Path,
    /// The fill; `None` for an unfilled path.
    pub fill: Option<Fill>,
    /// The stroke; `None` for an unstroked path.
    pub stroke: Option<Stroke>,
    /// True when the stroke is drawn before the fill (SVG's
    /// `paint-order: stroke`), so the fill covers the stroke's inner half.
    pub stroke_first: bool,
    /// How the fill's and the stroke's edges are drawn.
    pub edges: EdgeMode,
    /// The box a shape's geometry was laid out in, in the path's
    /// coordinates: a crisp outline is drawn with the geometry fitted to
    /// that box's edges moved onto the pixel grid, an inset one inside its
    /// edges (`testing/powerpoint-probes/axis-edges`). `None` takes the
    /// path's bounds.
    pub frame: Option<Rect>,
    /// The geometry laid out in a frame one unit wider and one unit taller,
    /// for a crisp outline whose geometry does not stretch with its frame;
    /// `None` for one that does.
    pub growth: Option<Box<Growth>>,
}

/// A shape's geometry laid out one unit wider and one unit taller than its
/// path, element for element, so a backend can lay it out again in a frame
/// it moves: PowerPoint 16.114 evaluates a shape's guides in the box it
/// moves onto the pixel grid, so a side placed by the box's shorter side (a
/// cube's depth) lands where that box puts it, up to 0.126 px from where
/// stretching each axis would (`testing/powerpoint-probes/axis-edges`,
/// `remaining`). Between two sizes a pixel apart the geometry is taken to
/// move in proportion.
#[derive(Clone, Debug, PartialEq)]
pub struct Growth {
    /// The path in a frame one unit wider.
    pub wider: Path,
    /// The path in a frame one unit taller.
    pub taller: Path,
}

impl PathItem {
    /// `path` filled with `fill`, unstroked.
    #[must_use]
    pub fn filled(path: Path, fill: Fill) -> Self {
        Self {
            path,
            fill: Some(fill),
            stroke: None,
            stroke_first: false,
            edges: EdgeMode::Smooth,
            frame: None,
            growth: None,
        }
    }

    /// `path` stroked with `stroke`, unfilled.
    #[must_use]
    pub fn stroked(path: Path, stroke: Stroke) -> Self {
        Self {
            path,
            fill: None,
            stroke: Some(stroke),
            stroke_first: false,
            edges: EdgeMode::Smooth,
            frame: None,
            growth: None,
        }
    }

    /// True when the item has a fill or a stroke.
    #[must_use]
    pub fn paints_anything(&self) -> bool {
        self.fill.is_some() || self.stroke.is_some()
    }
}

/// A clip: only the points inside the path show.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// The outline, in the group's user space.
    pub path: Path,
    /// Which points of a self-crossing outline are inside.
    pub rule: FillRule,
    /// How the clip's edge is drawn: [`EdgeMode::Crisp`] cuts the group on
    /// whole pixels.
    pub edges: EdgeMode,
}

/// Which value of a mask's drawing sets how much shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaskKind {
    /// The luminance times the alpha, as SVG's `<mask>` does by default.
    #[default]
    Luminance,
    /// The alpha alone.
    Alpha,
}

/// A mask: the group shows as much as the mask's drawing allows at each
/// point.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    /// Which value of the drawing counts.
    pub kind: MaskKind,
    /// What the mask draws, in the group's user space.
    pub items: Vec<Item>,
}

/// The line a group's items are moved with where a backend draws a line on
/// its pixels: a line's arrowheads and the mask that splits it into
/// compound lines or stops it under its heads go where the line goes.
///
/// PowerPoint 16.114 moves a connector's arrowheads with its line, and
/// draws a compound line's bands where it puts one line of the same width,
/// the gaps at their fractions of it (`testing/powerpoint-probes/axis-edges`,
/// `residue`).
#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    /// How the line's edges are drawn; [`EdgeMode::Smooth`] moves nothing.
    pub edges: EdgeMode,
    /// The line's path, in the group's user space.
    pub path: Path,
    /// The line's width as stated, in the group's user space.
    pub width: f64,
    /// The line item's frame ([`PathItem::frame`]).
    pub frame: Option<Rect>,
}

/// Items drawn together.
///
/// The group's `transform` maps its own space to its parent's; the clip,
/// mask and filter are in the group's own space. A backend draws the
/// items, applies the filter to their drawing, clips that, masks it, and
/// composites the result at the group's opacity: the order SVG applies a
/// `<g>`'s `filter`, `clip-path`, `mask` and `opacity` in.
#[derive(Clone, Default, PartialEq)]
pub struct Group {
    /// The map from the group's space to its parent's.
    pub transform: Affine,
    /// How opaque the group's result is.
    pub opacity: Opacity,
    /// The clip; `None` for none.
    pub clip: Option<Clip>,
    /// The mask; `None` for none.
    pub mask: Option<Box<Mask>>,
    /// The filter; `None` for none.
    pub filter: Option<Box<Filter>>,
    /// The deck element the group draws, for a per-node cache and a hit
    /// test; `None` for a group that is part of an element.
    pub key: Option<NodeKey>,
    /// The line the items are moved with on a target's pixels; `None` for
    /// none. A backend drawing no pixels ignores it.
    pub snap: Option<Box<Snap>>,
    /// Where a click on what the group draws goes (an element's
    /// `p:cNvPr` `a:hlinkClick`, a picture's and a shape's alike); `None`
    /// for none.
    pub link: Option<Link>,
    /// How the group's result meets what its parent has drawn before it.
    pub compose: Compose,
    /// Where the pointer coming onto what the group draws goes (an element's
    /// `p:cNvPr` `a:hlinkHover`); `None` for none. A backend writes none: a page
    /// has no such link.
    pub hover: Option<Link>,
    /// The box in the group's space its [`Group::link`] covers besides what the group draws: that
    /// of a shape which paints neither its inside nor its line; `None` where the drawing alone
    /// says where the link is.
    pub link_area: Option<Rect>,
    /// What the group draws, bottom first.
    pub items: Vec<Item>,
}

/// How a group's result meets what its parent has drawn before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compose {
    /// Laid over it.
    #[default]
    Over,
    /// Added to it, the premultiplied colours and the alphas alike, and held at full. A drawing
    /// faded to `1 - q` with another faded to `q` added is the mix of the two at `q`: where both
    /// are opaque so is the mix, which one laid over the other would not be. The parent's items
    /// are drawn apart from what lies behind the parent ([`Group::adds`]).
    Plus,
}

/// The group's fields; `compose` only when it is not laid over, `hover` and `link_area` only when
/// there is one, so a list without them prints as it did before the fields existed and hashes the
/// same (`GlyphRun`'s `Debug`).
impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("Group");
        out.field("transform", &self.transform)
            .field("opacity", &self.opacity)
            .field("clip", &self.clip)
            .field("mask", &self.mask)
            .field("filter", &self.filter)
            .field("key", &self.key)
            .field("snap", &self.snap)
            .field("link", &self.link);
        if self.compose != Compose::Over {
            out.field("compose", &self.compose);
        }
        if self.hover.is_some() {
            out.field("hover", &self.hover);
        }
        if self.link_area.is_some() {
            out.field("link_area", &self.link_area);
        }
        out.field("items", &self.items).finish()
    }
}

impl Group {
    /// A group drawing `items` with no transform, clip, mask or filter, fully opaque.
    #[must_use]
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items,
            ..Self::default()
        }
    }

    /// This group drawing `items` in place of its own, which are not copied.
    #[must_use]
    pub fn drawing(&self, items: Vec<Item>) -> Self {
        Self {
            transform: self.transform,
            opacity: self.opacity,
            clip: self.clip.clone(),
            mask: self.mask.clone(),
            filter: self.filter.clone(),
            key: self.key.clone(),
            snap: self.snap.clone(),
            link: self.link.clone(),
            compose: self.compose,
            hover: self.hover.clone(),
            link_area: self.link_area,
            items,
        }
    }

    /// True when the group changes nothing about how its items draw and
    /// carries nothing a backend must keep: no transform, clip, mask,
    /// filter, snap, key or link, full opacity, laid over its parent's drawing and adding none
    /// of its items. A backend may draw such a group's items as if they were its parent's.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.transform == Affine::IDENTITY
            && self.opacity == Opacity::OPAQUE
            && self.clip.is_none()
            && self.mask.is_none()
            && self.filter.is_none()
            && self.snap.is_none()
            && self.key.is_none()
            && self.link.is_none()
            && self.compose == Compose::Over
            && self.hover.is_none()
            && !self.adds()
    }

    /// Whether the group adds one of its items to those before it ([`Compose::Plus`]): it is then
    /// drawn apart from what lies behind it, as a faded group is.
    #[must_use]
    pub fn adds(&self) -> bool {
        self.items
            .iter()
            .any(|i| matches!(i, Item::Group(g) if g.compose == Compose::Plus))
    }
}

impl Item {
    /// Every item nested in this one (inside groups, masks, patterns and
    /// filter images), this one first, depth first.
    pub fn visit(
        &self,
        f: &mut dyn FnMut(&Item) -> Result<(), DrawError>,
    ) -> Result<(), DrawError> {
        f(self)?;
        match self {
            Self::Path(p) => {
                for paint in p
                    .fill
                    .iter()
                    .map(|fill| &fill.paint)
                    .chain(p.stroke.iter().map(|s| &s.paint))
                {
                    visit_paint(paint, f)?;
                }
            }
            Self::Glyphs(run) => {
                for paint in run
                    .fill
                    .iter()
                    .map(|fill| &fill.paint)
                    .chain(run.stroke.iter().map(|s| &s.paint))
                {
                    visit_paint(paint, f)?;
                }
            }
            Self::Picture(_) => {}
            Self::Group(g) => {
                if let Some(mask) = &g.mask {
                    visit_all(&mask.items, f)?;
                }
                if let Some(filter) = &g.filter {
                    for primitive in filter.primitives() {
                        if let Primitive::Image { items } = primitive {
                            visit_all(items, f)?;
                        }
                    }
                }
                visit_all(&g.items, f)?;
            }
            Self::Warp(w) => visit_group(w.source(), f)?,
        }
        Ok(())
    }
}

/// Every item a warp's source group holds, as [`Item::visit`] walks a group's.
fn visit_group(
    g: &Group,
    f: &mut dyn FnMut(&Item) -> Result<(), DrawError>,
) -> Result<(), DrawError> {
    if let Some(mask) = &g.mask {
        visit_all(&mask.items, f)?;
    }
    if let Some(filter) = &g.filter {
        for primitive in filter.primitives() {
            if let Primitive::Image { items } = primitive {
                visit_all(items, f)?;
            }
        }
    }
    visit_all(&g.items, f)
}

fn visit_paint(
    paint: &Paint,
    f: &mut dyn FnMut(&Item) -> Result<(), DrawError>,
) -> Result<(), DrawError> {
    if let Paint::Pattern(pattern) = paint {
        visit_all(&pattern.items, f)?;
    }
    Ok(())
}

pub(crate) fn visit_all(
    items: &[Item],
    f: &mut dyn FnMut(&Item) -> Result<(), DrawError>,
) -> Result<(), DrawError> {
    items.iter().try_for_each(|item| item.visit(f))
}

#[cfg(test)]
mod tests {
    use typecore_color::{ResolvedColor, Rgb};

    use super::*;
    use crate::geom::Rect;
    use crate::node::Jump;
    use crate::paint::Pattern;

    fn square() -> Path {
        Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)).expect("valid")
    }

    fn red() -> Fill {
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(255, 0, 0))),
            rule: FillRule::NonZero,
        }
    }

    fn leaf() -> Item {
        Item::Path(PathItem::filled(square(), red()))
    }

    fn count(item: &Item) -> usize {
        let mut n = 0;
        item.visit(&mut |_| {
            n += 1;
            Ok(())
        })
        .expect("the counter never fails");
        n
    }

    #[test]
    fn a_path_item_paints_when_it_has_a_fill_or_a_stroke() {
        assert!(PathItem::filled(square(), red()).paints_anything());
        let bare = PathItem {
            path: square(),
            fill: None,
            stroke: None,
            stroke_first: false,
            edges: EdgeMode::Smooth,
            frame: None,
            growth: None,
        };
        assert!(!bare.paints_anything());
    }

    #[test]
    fn a_path_item_draws_smooth_edges_unless_asked_for_crisp_ones() {
        // Crisp edges are the exception SlideGlance 1 asked for site by
        // site; every other path is anti-aliased.
        assert_eq!(PathItem::filled(square(), red()).edges, EdgeMode::Smooth);
        let stroke = Stroke::new(red().paint, 1.0).expect("valid");
        assert_eq!(PathItem::stroked(square(), stroke).edges, EdgeMode::Smooth);
        assert_eq!(EdgeMode::default(), EdgeMode::Smooth);
    }

    #[test]
    fn a_new_group_is_plain_and_any_effect_makes_it_not() {
        assert!(Group::new(vec![leaf()]).is_plain());
        let mut faded = Group::new(vec![leaf()]);
        faded.opacity = Opacity::new(0.5).expect("valid");
        assert!(!faded.is_plain());
        let mut moved = Group::new(vec![leaf()]);
        moved.transform = Affine::translate(1.0, 0.0);
        assert!(!moved.is_plain());
        let mut clipped = Group::new(vec![leaf()]);
        clipped.clip = Some(Clip {
            path: square(),
            rule: FillRule::EvenOdd,
            edges: EdgeMode::Crisp,
        });
        assert!(!clipped.is_plain());
        // A key or a link changes no pixel, but a backend drawing the
        // items into the parent would drop the element's identity or its
        // link annotation.
        let mut keyed = Group::new(vec![leaf()]);
        keyed.key = Some(NodeKey::new("cover#title").expect("valid"));
        assert!(!keyed.is_plain());
        let mut linked = Group::new(vec![leaf()]);
        linked.link = Some(Link::Url("https://example.com".into()));
        assert!(!linked.is_plain());
        // An item added to those before it is added to the group's own drawing alone.
        let mut added = Group::new(vec![leaf()]);
        added.compose = Compose::Plus;
        assert!(!added.is_plain());
        let mixed = Group::new(vec![leaf(), Item::Group(added)]);
        assert!(mixed.adds() && !mixed.is_plain());
        let mut pointed = Group::new(vec![leaf()]);
        pointed.hover = Some(Link::Internal(Jump::Next));
        assert!(!pointed.is_plain());
    }

    #[test]
    fn a_link_for_the_pointer_is_printed_only_where_there_is_one() {
        let mut group = Group::new(vec![leaf()]);
        assert!(!format!("{group:?}").contains("hover"));
        group.hover = Some(Link::Internal(Jump::Next));
        assert!(format!("{group:?}").contains("hover: Some(Internal(Next))"));
        assert!(!format!("{group:?}").contains("link_area"));
        group.link_area = Some(Rect::new(0.0, 0.0, 4.0, 2.0));
        assert!(format!("{group:?}").contains("link_area: Some("));
    }

    #[test]
    fn a_visit_reaches_items_inside_masks_filters_and_patterns() {
        let pattern = Pattern::new(
            Rect::new(0.0, 0.0, 4.0, 4.0),
            Affine::IDENTITY,
            vec![leaf()],
        )
        .expect("valid");
        let patterned = Item::Path(PathItem::filled(
            square(),
            Fill {
                paint: Paint::Pattern(Box::new(pattern)),
                rule: FillRule::NonZero,
            },
        ));
        let filter = Filter::new(
            Rect::new(0.0, 0.0, 10.0, 10.0),
            vec![Primitive::Image {
                items: vec![leaf()],
            }],
        )
        .expect("valid");
        let mut group = Group::new(vec![patterned]);
        group.mask = Some(Box::new(Mask {
            kind: MaskKind::Luminance,
            items: vec![leaf()],
        }));
        group.filter = Some(Box::new(filter));
        // The group, the mask's leaf, the filter image's leaf, the patterned
        // path and the pattern tile's leaf.
        assert_eq!(count(&Item::Group(group)), 5);
    }

    #[test]
    fn a_visit_stops_at_the_first_error() {
        let group = Item::Group(Group::new(vec![leaf(), leaf(), leaf()]));
        let mut seen = 0;
        let result = group.visit(&mut |item| {
            seen += 1;
            match item {
                Item::Path(_) => Err(DrawError::PaintsNothing),
                _ => Ok(()),
            }
        });
        assert_eq!(result, Err(DrawError::PaintsNothing));
        assert_eq!(seen, 2, "the group, then the first leaf");
    }
}
