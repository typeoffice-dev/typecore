//! Shape editing answers on the page: a geometry's paths as point editing shows them and the
//! map that puts them on the page, an element's filled region for shape merge, the adjust
//! handles of a text warp, and a picture's crop.
//!
//! The geometry is answered by `typeslides-model` in the element's own box, in EMU
//! ([`Definition::edit_path`] and its shape merge); this module
//! carries it to the page with the map the drawing used. A warp's handles stand in the frame
//! the warp bends the words in, which the text drawing recorded ([`WarpFrame`]); a picture's
//! crop is read from the values the picture was drawn with ([`PictureCrop`]), through the same
//! rule that placed it ([`stretched_picture_box`]).

use std::collections::BTreeMap;

use typecore_draw::{Affine, Point, Rect};
use typecore_model::geometry::{Contour, Definition, EditPath};

use super::edit::{ElementFrame, ElementGeometry, OutlinePart, PlacedHandle, outline};
use crate::fill::picture::stretched_picture_box;
use crate::geometry::Geometry;
use crate::spec::fill::RelRect;
use crate::units::EMU_PER_PX;

/// The frame a body's warp (`a:prstTxWarp`) is evaluated in: the warp's geometry and adjust
/// values, the body's frame size in px, and the map from that frame into the element's box.
#[derive(Clone, Debug, PartialEq)]
pub struct WarpFrame {
    pub definition: Definition,
    pub adjust: BTreeMap<String, f64>,
    pub width: f64,
    pub height: f64,
    pub to_box: Affine,
}

/// The fraction of a picture each side of its frame leaves out (`a:srcRect`), or of the frame
/// each side of the picture's area leaves free (`a:fillRect`); a negative value pads instead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CropRect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl CropRect {
    /// Each side in thousandths of a percent, rounded, as `a:srcRect` writes it.
    #[must_use]
    pub fn written(&self) -> [i64; 4] {
        [self.left, self.top, self.right, self.bottom].map(|v| (v * 100_000.0).round() as i64)
    }

    /// The `a:fillRect` that lays the whole picture where this crop of it lays it: what the crop
    /// of a shape filled with a picture is written as. `None` for a crop that leaves the picture
    /// no size.
    #[must_use]
    pub fn as_inset(&self) -> Option<CropRect> {
        let (x, y, w, h) = stretched_picture_box(Some(&self.rel()), None);
        let shown = |cut: f64| cut.abs() >= f64::EPSILON;
        let across = shown(1.0 - self.left - self.right);
        let down = shown(1.0 - self.top - self.bottom);
        (across && down).then_some(CropRect {
            left: x,
            top: y,
            right: 1.0 - x - w,
            bottom: 1.0 - y - h,
        })
    }

    pub(crate) fn rel(&self) -> RelRect {
        RelRect {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

impl From<&RelRect> for CropRect {
    fn from(r: &RelRect) -> Self {
        CropRect {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }
}

/// A picture's crop as it was drawn: its `a:srcRect`, its `a:stretch/a:fillRect`, and the
/// picture's own size in px (an SVG's intrinsic size), `None` where it is not known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureCrop {
    pub src: CropRect,
    pub fill: CropRect,
    pub image: Option<(f64, f64)>,
}

impl PictureCrop {
    /// The crop of a picture whose whole lies at `whole` (x, y, width, height) of the unit box it
    /// fills, over all of that box: how the picture `a:fillRect` lays over a shape is cropped.
    /// `None` for a picture with no size.
    pub(crate) fn over(whole: (f64, f64, f64, f64), image: Option<(f64, f64)>) -> Option<Self> {
        let (x, y, w, h) = whole;
        (w.abs() >= f64::EPSILON && h.abs() >= f64::EPSILON).then(|| PictureCrop {
            src: CropRect {
                left: -x / w,
                top: -y / h,
                right: (x + w - 1.0) / w,
                bottom: (y + h - 1.0) / h,
            },
            fill: CropRect::default(),
            image,
        })
    }
}

/// How a picture is fitted to its frame by the crop commands: PowerPoint's 「채우기」 covers the
/// frame and cuts what spills over, 「맞춤」 shows the whole picture inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CropFit {
    Fill,
    Fit,
}

impl ElementGeometry {
    /// The map from the element's own box in EMU to the page in px: where the points of
    /// [`ElementGeometry::edit_path`] stand on the page.
    #[must_use]
    pub fn emu_to_slide(&self) -> Affine {
        self.box_to_page()
            .then(Affine::scale(1.0 / EMU_PER_PX, 1.0 / EMU_PER_PX))
    }

    /// The element's geometry as point editing shows it, in its own box in EMU; `None` for an
    /// element with no geometry.
    #[must_use]
    pub fn edit_path(&self) -> Option<EditPath> {
        let def = self.definition.as_ref()?;
        let f = &self.frame;
        Some(def.edit_path(f.width * EMU_PER_PX, f.height * EMU_PER_PX, &self.adjust))
    }

    /// The contours the element fills, on the page in EMU, turn and flip included: what a
    /// shape merge takes of it. Empty for an element with no geometry.
    #[must_use]
    pub fn merge_contours(&self) -> Vec<Contour> {
        let Some(path) = self.edit_path() else {
            return Vec::new();
        };
        let to_emu = Affine::scale(EMU_PER_PX, EMU_PER_PX).then(self.emu_to_slide());
        path.filled_contours(to_emu.matrix())
    }

    /// The map from the warp's frame in EMU to the page in px.
    fn warp_to_slide(&self, warp: &WarpFrame) -> Affine {
        self.box_to_page()
            .then(warp.to_box)
            .then(Affine::scale(1.0 / EMU_PER_PX, 1.0 / EMU_PER_PX))
    }

    /// The warp's size in EMU, rounded as the text drawing evaluates it, and its adjust values
    /// rounded as it reads them.
    fn warp_size(warp: &WarpFrame) -> ((f64, f64), BTreeMap<String, f64>) {
        let adjust = warp
            .adjust
            .iter()
            .filter(|(_, v)| v.is_finite())
            .map(|(k, v)| (k.clone(), v.round()))
            .collect();
        (
            (
                (warp.width * EMU_PER_PX).round(),
                (warp.height * EMU_PER_PX).round(),
            ),
            adjust,
        )
    }

    /// Every adjust handle of the element's text warp on the page, in the warp's order: the
    /// handles stand on the paths the words are bent onto. Empty for a body with no warp.
    #[must_use]
    pub fn warp_handles(&self) -> Vec<PlacedHandle> {
        let Some(warp) = &self.warp else {
            return Vec::new();
        };
        let ((w, h), adjust) = Self::warp_size(warp);
        if w <= 0.0 || h <= 0.0 {
            return Vec::new();
        }
        let at = self.warp_to_slide(warp);
        warp.definition
            .adjust_handles(w, h, &adjust)
            .into_iter()
            .enumerate()
            .map(|(index, handle)| {
                let (x, y) = handle.position();
                PlacedHandle {
                    index,
                    at: at.apply(Point::new(x, y)),
                    handle,
                }
            })
            .collect()
    }

    /// The warp's adjust values when its handle `index` is dragged to the page point `p`
    /// ([`Definition::adjust_to`]); `None` for no warp, no such handle or a frame with no
    /// extent.
    #[must_use]
    pub fn warp_adjust_to(&self, index: usize, p: Point) -> Option<BTreeMap<String, f64>> {
        let warp = self.warp.as_ref()?;
        let ((w, h), adjust) = Self::warp_size(warp);
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let local = self.warp_to_slide(warp).inverse()?.apply(p);
        warp.definition
            .adjust_to(index, w, h, &adjust, (local.x, local.y))
    }

    /// The paths the element's text warp bends its words onto with the adjust values `adjust` in
    /// place of its own, flattened in page px: what a drag of the warp's handle previews. Empty
    /// for a body with no warp.
    #[must_use]
    pub fn warp_outline_with(&self, adjust: &BTreeMap<String, f64>) -> Vec<OutlinePart> {
        let Some(warp) = &self.warp else {
            return Vec::new();
        };
        let geometry = Geometry::defined(warp.definition.clone(), adjust.clone());
        let at = self.box_to_page().then(warp.to_box);
        outline(Some(&geometry), warp.width, warp.height, at)
    }

    /// The corners of the whole picture on the page, the parts its crop leaves out included,
    /// from its top left clockwise: where the picture stands while it is cropped. `None` for an
    /// element drawn with no crop recorded.
    #[must_use]
    pub fn picture_corners(&self) -> Option<[Point; 4]> {
        let crop = self.crop.as_ref()?;
        let (x, y, w, h) = stretched_picture_box(Some(&crop.src.rel()), Some(&crop.fill.rel()));
        let (bw, bh) = (self.frame.width, self.frame.height);
        let at = self.box_to_page();
        let (x0, y0, x1, y1) = (x * bw, y * bh, (x + w) * bw, (y + h) * bh);
        Some([(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(px, py)| at.apply(Point::new(px, py))))
    }

    /// The whole picture in the element's box before its mirrors, px, the parts its crop leaves
    /// out included. `None` for an element drawn with no crop recorded.
    #[must_use]
    pub fn picture_box(&self) -> Option<Rect> {
        let crop = self.crop?;
        let (x, y, w, h) = stretched_picture_box(Some(&crop.src.rel()), Some(&crop.fill.rel()));
        let mirrored = |flip: bool, at: f64, extent: f64| if flip { 1.0 - at - extent } else { at };
        let (x, y) = (
            mirrored(self.frame.flip_h, x, w),
            mirrored(self.frame.flip_v, y, h),
        );
        let (bw, bh) = (self.frame.width, self.frame.height);
        Some(Rect::new(x * bw, y * bh, w * bw, h * bh))
    }

    /// The frame that shows the whole picture where it stands once it has no crop: what
    /// 「자르기」's 「원래대로」 gives it. `None` for an element drawn with no crop recorded and for
    /// a picture with no size.
    #[must_use]
    pub fn uncropped_frame(&self) -> Option<ElementFrame> {
        let fill = self.crop?.fill;
        let whole = self.picture_box()?;
        let (left, right) = match self.frame.flip_h {
            true => (fill.right, fill.left),
            false => (fill.left, fill.right),
        };
        let (top, bottom) = match self.frame.flip_v {
            true => (fill.bottom, fill.top),
            false => (fill.top, fill.bottom),
        };
        let (width, height) = (
            whole.width / (1.0 - left - right),
            whole.height / (1.0 - top - bottom),
        );
        let sized = |v: f64| v.is_finite() && v > 0.0;
        (sized(width) && sized(height)).then(|| {
            self.frame.reboxed(Rect::new(
                whole.x - left * width,
                whole.y - top * height,
                width,
                height,
            ))
        })
    }

    /// The place of the page point `p` in the whole picture, as fractions of its width and its
    /// height from its top left: the crop, the turn and the mirrors are counted, so it names the
    /// pixel drawn there. `None` outside the element's box, where a crop reaching past the
    /// picture's edges shows none of it, and for an element drawn with no crop recorded.
    #[must_use]
    pub fn picture_place(&self, p: Point) -> Option<(f64, f64)> {
        let crop = self.crop.as_ref()?;
        let at = self.to_box(p)?;
        let (x, y, w, h) = stretched_picture_box(Some(&crop.src.rel()), Some(&crop.fill.rel()));
        // The place along one side: `at` and `extent` in px of the box, `from` and `whole` the
        // picture's start and length as fractions of it.
        let along = |at: f64, extent: f64, from: f64, whole: f64| {
            let share = at / extent;
            let place = (share - from) / whole;
            let inside = |v: f64| (0.0..=1.0).contains(&v);
            (inside(share) && inside(place)).then_some(place)
        };
        Some((
            along(at.x, self.frame.width, x, w)?,
            along(at.y, self.frame.height, y, h)?,
        ))
    }

    /// The `a:srcRect` that draws the whole picture with its corners at `picture` (page px,
    /// top left first, as [`ElementGeometry::picture_corners`] answers) inside the element
    /// framed at `frame` (its parent's space, px), its fill rectangle kept: dragging a crop
    /// handle moves `frame` and keeps the picture, dragging the picture moves `picture` and
    /// keeps the frame. `None` for no crop recorded, a frame with no extent or a picture with
    /// no size.
    #[must_use]
    pub fn crop_for(&self, frame: &ElementFrame, picture: [Point; 4]) -> Option<CropRect> {
        let crop = self.crop.as_ref()?;
        let to_box = self.to_page.then(frame.affine()).inverse()?;
        let [tl, _, br, _] = picture.map(|p| to_box.apply(p));
        let (pw, ph) = (br.x - tl.x, br.y - tl.y);
        if pw.abs() < f64::EPSILON || ph.abs() < f64::EPSILON {
            return None;
        }
        let (bw, bh) = (frame.width, frame.height);
        let f = crop.fill;
        let (fl, ft, fr, fb) = (
            f.left * bw,
            f.top * bh,
            (1.0 - f.right) * bw,
            (1.0 - f.bottom) * bh,
        );
        Some(CropRect {
            left: (fl - tl.x) / pw,
            top: (ft - tl.y) / ph,
            right: (br.x - fr) / pw,
            bottom: (br.y - fb) / ph,
        })
    }

    /// The `a:srcRect` the crop command `fit` gives the picture in its frame: the whole
    /// picture scaled at its own proportions, centred on the frame's fill area, to cover it
    /// ([`CropFit::Fill`]) or to stand inside it ([`CropFit::Fit`]). `None` for no crop
    /// recorded or a picture whose size is not known.
    #[must_use]
    pub fn crop_fitted(&self, fit: CropFit) -> Option<CropRect> {
        let crop = self.crop.as_ref()?;
        let (iw, ih) = crop.image?;
        let f = crop.fill;
        let aw = self.frame.width * (1.0 - f.left - f.right);
        let ah = self.frame.height * (1.0 - f.top - f.bottom);
        if iw <= 0.0 || ih <= 0.0 || aw <= 0.0 || ah <= 0.0 {
            return None;
        }
        let scale = match fit {
            CropFit::Fill => (aw / iw).max(ah / ih),
            CropFit::Fit => (aw / iw).min(ah / ih),
        };
        let (pw, ph) = (iw * scale, ih * scale);
        // The share of the picture each side leaves out, split evenly.
        let x = (pw - aw) / 2.0 / pw;
        let y = (ph - ah) / 2.0 / ph;
        Some(CropRect {
            left: x,
            top: y,
            right: x,
            bottom: y,
        })
    }
}
