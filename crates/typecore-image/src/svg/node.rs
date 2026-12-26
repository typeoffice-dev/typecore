//! The nodes of a `usvg` tree as display list items: groups with their
//! transform, opacity, clip, mask and filters; paths; pictures; text as
//! the outlines `usvg` set it in.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, DisplayList, EdgeMode, Fill, FillRule, Group, ImageData, ImageFormat, ImageId,
    Item, Mask, MaskKind, Opacity, Paint, Path, PathEl, PathItem, Picture, Point, Rect,
};
use usvg::tiny_skia_path::PathSegment;

use super::SvgLoss;
use crate::{ImageError, PictureWork, decode_within};

/// The state of one document being read: the list whose image table the
/// embedded pictures go into, the strokes that keep their width on the list,
/// and what was lost so far.
pub(super) struct Reader<'l> {
    list: &'l mut DisplayList,
    fixed: FixedStrokes,
    losses: Vec<SvgLoss>,
    /// The raster pictures decoded, by their bytes: `None` for one the decoder refused.
    pictures: HashMap<Arc<Vec<u8>>, Option<ImageId>>,
    /// What is left to the pictures of the page.
    work: &'l mut PictureWork,
}

/// The elements of the document whose stroke width is a width on the list
/// (`vector-effect="non-scaling-stroke"`), by id, and the transform from the
/// document's root to the list. A nested document's ids are its own, so
/// none of its strokes is taken for one of these.
pub(super) struct FixedStrokes {
    ids: BTreeSet<String>,
    root: Affine,
    nested: usize,
}

impl FixedStrokes {
    pub(super) fn new(ids: BTreeSet<String>, root: Affine) -> Self {
        Self {
            ids,
            root,
            nested: 0,
        }
    }

    /// The width `p`'s stroke of `width` is drawn at in its own coordinates:
    /// `width` itself, or for a stroke that does not scale, `width` on the
    /// list divided by the scale `p` is drawn at there.
    fn width(&self, p: &usvg::Path, width: f64) -> f64 {
        if self.nested > 0 || p.id().is_empty() || !self.ids.contains(p.id()) {
            return width;
        }
        let [a, b, c, d, _, _] = self.root.then(affine(p.abs_transform())).matrix();
        let scale = (a * d - b * c).abs().sqrt();
        if scale.is_finite() && scale > 0.0 {
            width / scale
        } else {
            width
        }
    }
}

impl<'l> Reader<'l> {
    pub(super) fn new(
        list: &'l mut DisplayList,
        fixed: FixedStrokes,
        work: &'l mut PictureWork,
    ) -> Self {
        Self {
            list,
            fixed,
            losses: Vec::new(),
            pictures: HashMap::new(),
            work,
        }
    }

    /// Records `loss`, once per kind.
    pub(super) fn lose(&mut self, loss: SvgLoss) {
        if !self.losses.contains(&loss) {
            self.losses.push(loss);
        }
    }

    /// What was lost, in order.
    pub(super) fn into_losses(mut self) -> Vec<SvgLoss> {
        self.losses.sort();
        self.losses
    }

    /// `g` as a group: its children, then its filters, clip, mask, opacity
    /// and transform, in the order SVG applies them.
    pub(super) fn group(&mut self, g: &usvg::Group) -> Result<Group, ImageError> {
        let mut items = Vec::new();
        for child in g.children() {
            self.node(child, &mut items)?;
        }
        // A group's blend mode (`mix-blend-mode`) is drawn as normal: PowerPoint 16.114 drew
        // every one of the sixteen modes, isolated or not, as normal over orange, blue and
        // white (testing/powerpoint-probes/pictures-text, `svgblend`).
        // Each filter reads the result of the one before it: the first is
        // the innermost group, and the last is the element's own.
        // SVG draws nothing for an element whose filter cannot be applied;
        // the element is drawn unfiltered here and the loss is named instead.
        let mut filters = Vec::new();
        for f in g.filters() {
            if let Some(filter) = self.filter(f)? {
                filters.push(filter);
            }
        }
        let last = filters.pop();
        for filter in filters {
            let mut inner = Group::new(items);
            inner.filter = Some(Box::new(filter));
            items = vec![Item::Group(inner)];
        }
        let mut out = Group::new(items);
        out.filter = last.map(Box::new);
        out.transform = affine(g.transform());
        out.opacity = Opacity::new(f64::from(g.opacity().get()))?;
        let clip_mask = match g.clip_path() {
            Some(clip) => self.clip(clip, &mut out)?,
            None => None,
        };
        if let Some(mask) = g.mask() {
            out.mask = Some(Box::new(self.mask(mask)?));
        }
        // A clip that is not one path is an alpha mask: when the group also
        // has a mask, the clip's mask goes on a group of its own round it.
        if let Some(clip_mask) = clip_mask {
            if out.mask.is_some() {
                let inner = Group {
                    mask: out.mask.take(),
                    ..Group::new(std::mem::take(&mut out.items))
                };
                out.items = vec![Item::Group(inner)];
            }
            out.mask = Some(Box::new(clip_mask));
        }
        Ok(out)
    }

    fn node(&mut self, node: &usvg::Node, out: &mut Vec<Item>) -> Result<(), ImageError> {
        match node {
            usvg::Node::Group(g) => {
                let group = self.group(g)?;
                if !group.items.is_empty() {
                    out.push(Item::Group(group));
                }
            }
            usvg::Node::Path(p) => self.path(p, out)?,
            usvg::Node::Image(image) => self.image(image, out)?,
            usvg::Node::Text(text) => {
                let group = self.group(text.flattened())?;
                if !group.items.is_empty() {
                    out.push(Item::Group(group));
                }
            }
        }
        Ok(())
    }

    /// A path: its fill and stroke on one item, or apart where a pattern's
    /// opacity needs a group of its own.
    fn path(&mut self, p: &usvg::Path, out: &mut Vec<Item>) -> Result<(), ImageError> {
        if !p.is_visible() {
            return Ok(());
        }
        let Some(path) = path(p.data())? else {
            return Ok(());
        };
        let edges = if p.rendering_mode().use_shape_antialiasing() {
            EdgeMode::Smooth
        } else {
            EdgeMode::Crisp
        };
        let fill = match p.fill() {
            Some(f) => self.fill(f)?,
            None => None,
        };
        let stroke = match p.stroke() {
            Some(s) => {
                let width = self.fixed.width(p, f64::from(s.width().get()));
                self.stroke(s, width)?
            }
            None => None,
        };
        let stroke_first = p.paint_order() == usvg::PaintOrder::StrokeAndFill;
        let one = |fill: Option<Fill>, stroke| PathItem {
            path: path.clone(),
            fill,
            stroke,
            stroke_first,
            edges,
            frame: None,
            growth: None,
        };
        let faded = |item: PathItem, opacity: Option<Opacity>| match opacity {
            Some(opacity) => Item::Group(Group {
                opacity,
                ..Group::new(vec![Item::Path(item)])
            }),
            None => Item::Path(item),
        };
        match (fill, stroke) {
            (None, None) => {}
            (Some((fill, None)), Some((stroke, None))) => {
                out.push(Item::Path(one(Some(fill), Some(stroke))));
            }
            (fill, stroke) => {
                let mut parts = Vec::new();
                if let Some((f, opacity)) = fill {
                    parts.push(faded(one(Some(f), None), opacity));
                }
                if let Some((s, opacity)) = stroke {
                    parts.push(faded(one(None, Some(s)), opacity));
                }
                if stroke_first {
                    parts.reverse();
                }
                out.extend(parts);
            }
        }
        Ok(())
    }

    /// A picture: a raster one decoded into the list's image table, a
    /// nested SVG read as a group of its own drawn into the picture's box.
    fn image(&mut self, image: &usvg::Image, out: &mut Vec<Item>) -> Result<(), ImageError> {
        if !image.is_visible() {
            return Ok(());
        }
        let size = image.size();
        let (w, h) = (f64::from(size.width()), f64::from(size.height()));
        let (format, bytes) = match image.kind() {
            usvg::ImageKind::JPEG(bytes) => (ImageFormat::Jpeg, bytes),
            usvg::ImageKind::PNG(bytes) => (ImageFormat::Png, bytes),
            usvg::ImageKind::GIF(bytes) => (ImageFormat::Gif, bytes),
            usvg::ImageKind::WEBP(bytes) => (ImageFormat::Webp, bytes),
            usvg::ImageKind::SVG(tree) => {
                let inner = tree.size();
                self.fixed.nested += 1;
                let group = self.group(tree.root());
                self.fixed.nested -= 1;
                let mut group = group?;
                group.transform =
                    Affine::scale(w / f64::from(inner.width()), h / f64::from(inner.height()))
                        .then(group.transform);
                if !group.items.is_empty() {
                    out.push(Item::Group(group));
                }
                return Ok(());
            }
        };
        let id = match self.pictures.get(bytes) {
            Some(known) => *known,
            None => {
                let decoded = self.decoded(format, bytes, (w, h))?;
                self.pictures.insert(bytes.clone(), decoded);
                decoded
            }
        };
        let Some(id) = id else {
            return Ok(());
        };
        out.push(Item::Picture(Picture::new(
            id,
            Rect::new(0.0, 0.0, w, h),
            None,
        )?));
        Ok(())
    }

    /// The raster picture `bytes`, which states `size`, in the list's image table; `None` for one
    /// the decoder refuses or the page has nothing left for.
    fn decoded(
        &mut self,
        format: ImageFormat,
        bytes: &Arc<Vec<u8>>,
        size: (f64, f64),
    ) -> Result<Option<ImageId>, ImageError> {
        let encoded = ImageData {
            format,
            bytes: Arc::from(bytes.as_slice()),
            width: size.0 as u32,
            height: size.1 as u32,
        };
        let most = self.work.open(encoded.width, encoded.height);
        let Some(pixels) = most.and_then(|most| decode_within(&encoded, most).ok()) else {
            self.lose(SvgLoss::UnreadPicture);
            return Ok(None);
        };
        self.work.hold(pixels.width, pixels.height);
        Ok(self.list.add_image(pixels.into_image_data()?))
    }

    /// The clip of `clip`: set on `group` when it is one path drawn with
    /// no transform of its own and no clip of its own; otherwise returned as
    /// the alpha mask that cuts the same points.
    fn clip(
        &mut self,
        clip: &usvg::ClipPath,
        group: &mut Group,
    ) -> Result<Option<Mask>, ImageError> {
        let root = clip.root();
        if clip.clip_path().is_none()
            && let [usvg::Node::Path(p)] = root.children()
            && root.transform().is_identity()
            && p.is_visible()
        {
            let rule = p.fill().map_or(FillRule::NonZero, |f| rule(f.rule()));
            let edges = if p.rendering_mode().use_shape_antialiasing() {
                EdgeMode::Smooth
            } else {
                EdgeMode::Crisp
            };
            let path = path(p.data())?.map(|path| path.transformed(affine(clip.transform())));
            group.clip = Some(Clip {
                // A clip path with no outline shows nothing: an empty
                // rectangle cuts every point away.
                path: match path {
                    Some(path) => path,
                    None => Path::rect(Rect::default())?,
                },
                rule,
                edges,
            });
            return Ok(None);
        }
        let mut items = Vec::new();
        self.clip_items(root, &mut items)?;
        let mut inner = Group::new(items);
        inner.transform = affine(clip.transform());
        if let Some(nested) = clip.clip_path() {
            let mut holder = Group::new(Vec::new());
            if let Some(mask) = self.clip(nested, &mut holder)? {
                inner.mask = Some(Box::new(mask));
            }
            inner.clip = holder.clip;
        }
        Ok(Some(Mask {
            kind: MaskKind::Alpha,
            items: vec![Item::Group(inner)],
        }))
    }

    /// The paths of a clip's tree filled opaque, each with its own rule,
    /// inside the groups that place them.
    fn clip_items(&mut self, g: &usvg::Group, out: &mut Vec<Item>) -> Result<(), ImageError> {
        for child in g.children() {
            match child {
                usvg::Node::Path(p) if p.is_visible() => {
                    if let Some(path) = path(p.data())? {
                        let rule = p.fill().map_or(FillRule::NonZero, |f| rule(f.rule()));
                        out.push(Item::Path(PathItem::filled(
                            path,
                            Fill {
                                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
                                rule,
                            },
                        )));
                    }
                }
                usvg::Node::Group(inner) => {
                    let mut items = Vec::new();
                    self.clip_items(inner, &mut items)?;
                    let mut group = Group::new(items);
                    group.transform = affine(inner.transform());
                    if let Some(clip) = inner.clip_path()
                        && let Some(mask) = self.clip(clip, &mut group)?
                    {
                        group.mask = Some(Box::new(mask));
                    }
                    out.push(Item::Group(group));
                }
                usvg::Node::Text(text) => self.clip_items(text.flattened(), out)?,
                usvg::Node::Path(_) | usvg::Node::Image(_) => {}
            }
        }
        Ok(())
    }

    /// The mask of `mask`: its tree cut to its region, under its own mask
    /// when it has one.
    fn mask(&mut self, mask: &usvg::Mask) -> Result<Mask, ImageError> {
        let content = self.group(mask.root())?;
        let mut region = Group::new(vec![Item::Group(content)]);
        region.clip = Some(Clip {
            path: Path::rect(rect(mask.rect()))?,
            rule: FillRule::NonZero,
            edges: EdgeMode::Smooth,
        });
        if let Some(nested) = mask.mask() {
            region.mask = Some(Box::new(self.mask(nested)?));
        }
        Ok(Mask {
            kind: match mask.kind() {
                usvg::MaskType::Luminance => MaskKind::Luminance,
                usvg::MaskType::Alpha => MaskKind::Alpha,
            },
            items: vec![Item::Group(region)],
        })
    }
}

/// `usvg`'s map as the display list's.
pub(super) fn affine(t: usvg::Transform) -> Affine {
    Affine::new([
        f64::from(t.sx),
        f64::from(t.ky),
        f64::from(t.kx),
        f64::from(t.sy),
        f64::from(t.tx),
        f64::from(t.ty),
    ])
}

pub(super) fn rect(r: usvg::NonZeroRect) -> Rect {
    Rect::new(
        f64::from(r.x()),
        f64::from(r.y()),
        f64::from(r.width()),
        f64::from(r.height()),
    )
}

pub(super) fn rule(rule: usvg::FillRule) -> FillRule {
    match rule {
        usvg::FillRule::NonZero => FillRule::NonZero,
        usvg::FillRule::EvenOdd => FillRule::EvenOdd,
    }
}

pub(super) fn color(c: usvg::Color, alpha: f32) -> ResolvedColor {
    ResolvedColor::new(Rgb::new(c.red, c.green, c.blue), f64::from(alpha))
}

/// `data` as a display list path; `None` for one with no segment.
pub(super) fn path(data: &usvg::tiny_skia_path::Path) -> Result<Option<Path>, ImageError> {
    let p = |pt: usvg::tiny_skia_path::Point| Point::new(f64::from(pt.x), f64::from(pt.y));
    let els: Vec<PathEl> = data
        .segments()
        .map(|segment| match segment {
            PathSegment::MoveTo(a) => PathEl::MoveTo(p(a)),
            PathSegment::LineTo(a) => PathEl::LineTo(p(a)),
            PathSegment::QuadTo(c, a) => PathEl::QuadTo(p(c), p(a)),
            PathSegment::CubicTo(c1, c2, a) => PathEl::CubicTo(p(c1), p(c2), p(a)),
            PathSegment::Close => PathEl::Close,
        })
        .collect();
    if els.is_empty() {
        return Ok(None);
    }
    Ok(Some(Path::new(els)?))
}
