//! The EMF+ side of the SVG player (MS-EMFPLUS).
//!
//! [`State`] holds what the EMF+ records set up (the object table, the
//! world and page transforms, the clip, the saved states) and turns each
//! drawing record into SVG elements. The player in `svg/mod.rs` hands
//! every EMF+ record here and pushes the elements that come back.
//!
//! Coordinates: EMF+ maps world space through the world transform and
//! then the page transform (page unit and scale, with the header's
//! logical DPI) into device space, the reference device's pixels. The
//! EMF records' SVG document is laid out in those same device pixels
//! (its view box is the header's bounds, which MS-EMF states in device
//! units), so EMF+ device coordinates are written unchanged.

mod clip;
mod draw;
mod geometry;
mod paint;
#[cfg(test)]
mod record_tests;
mod text;
mod transform;

use self::{
    clip::{Clip, Region},
    geometry::{
        Matrix, Outline, Point, arc, beziers, cardinal_spline, ellipse,
        path_outline, pie,
    },
    paint::{Brush, Pen},
};
use crate::{
    converter::{
        PlayError,
        emf_plus::bitmap::DecodedBitmap,
        svg::{node::Node, work::Work},
    },
    imports::*,
    parser::emf_plus::{
        CombineMode, EmfPlusBeginContainer, EmfPlusBeginContainerNoParams,
        EmfPlusBrushIdOrColor, EmfPlusClear, EmfPlusDrawArc,
        EmfPlusDrawBeziers, EmfPlusDrawClosedCurve, EmfPlusDrawCurve,
        EmfPlusDrawEllipse, EmfPlusDrawImage, EmfPlusDrawImagePoints,
        EmfPlusDrawLines, EmfPlusDrawPath, EmfPlusDrawPie, EmfPlusDrawRects,
        EmfPlusEndContainer, EmfPlusFillClosedCurve, EmfPlusFillEllipse,
        EmfPlusFillPath, EmfPlusFillPie, EmfPlusFillPolygon, EmfPlusFillRects,
        EmfPlusFillRegion, EmfPlusHeader, EmfPlusMultiplyWorldTransform,
        EmfPlusOffsetClip, EmfPlusResetClip, EmfPlusResetWorldTransform,
        EmfPlusRestore, EmfPlusRotateWorldTransform, EmfPlusSave,
        EmfPlusScaleWorldTransform, EmfPlusSetClipPath, EmfPlusSetClipRect,
        EmfPlusSetClipRegion, EmfPlusSetPageTransform,
        EmfPlusSetWorldTransform, EmfPlusTranslateWorldTransform, UnitType,
        objects::{
            EmfPlusFont, EmfPlusImageData, EmfPlusObjectData, EmfPlusPath,
            EmfPlusPoints, EmfPlusRectData, EmfPlusRectF, EmfPlusRegion,
            EmfPlusStringFormat,
        },
    },
};

/// The data an SVG image element needs for one DrawImage record,
/// borrowing the encoded image from the stored bitmap.
#[derive(Clone, Debug)]
pub(super) struct DrawImage<'a> {
    pub href: &'a str,
    pub image_width: i32,
    pub image_height: i32,
    pub source: EmfPlusRectF,
    pub destination: EmfPlusRectF,
}

/// An object of the EMF+ object table other than an image.
#[derive(Clone, Debug)]
enum Object {
    Brush(Brush),
    Pen(Box<Pen>),
    Path(EmfPlusPath),
    Region(EmfPlusRegion),
    Font(EmfPlusFont),
    StringFormat(Box<EmfPlusStringFormat>),
}

/// The graphics state that Save and BeginContainer records keep and
/// Restore and EndContainer records bring back.
#[derive(Clone, Debug)]
struct Graphics {
    world: Matrix,
    page_unit: UnitType,
    page_scale: f64,
    /// The transform of the enclosing containers, applied after the
    /// page transform.
    container: Matrix,
    clip: Region,
}

impl Default for Graphics {
    fn default() -> Self {
        Self {
            world: Matrix::IDENTITY,
            // GDI+ starts a graphics with the display unit at scale 1.
            page_unit: UnitType::UnitTypeDisplay,
            page_scale: 1.0,
            container: Matrix::IDENTITY,
            clip: Region::Infinite,
        }
    }
}

/// What the EMF+ records of a metafile have set up so far.
///
/// The object table, transforms and Dual flag persist across the
/// EMR_COMMENT records of a metafile: an object created in one comment
/// can be drawn by a record in a later comment. Framing and record
/// parsing are handled by
/// [`EmfPlusDispatcher`](crate::converter::EmfPlusDispatcher) and
/// bitmap decoding by [`DecodedBitmap`].
#[derive(Clone, Debug)]
pub(super) struct State {
    images: BTreeMap<u8, StoredBitmap>,
    objects: BTreeMap<u8, Object>,
    /// The bytes each object was read from.
    sizes: BTreeMap<u8, usize>,
    /// What is left to the records of the whole metafile, the EMF ones
    /// too.
    pub work: Work,
    // In an EMF+ Dual metafile the same graphics are also described by
    // EMF records, which the EMF playback path renders; drawing the EMF+
    // records too would double-draw, so EMF+ drawing is suppressed and
    // the EMF path is trusted. An EMF+ Only metafile has no EMF fallback,
    // so its EMF+ records must be rendered.
    dual: bool,
    /// The reference device's logical DPI from the EmfPlusHeader.
    dpi: (f64, f64),
    /// Whether the reference device is a video display, which decides
    /// the size of the display unit.
    video_display: bool,
    graphics: Graphics,
    /// The states pushed by Save and BeginContainer records, with the
    /// stack index each record names; the two share one stack in GDI+.
    stack: Vec<(u32, Graphics)>,
    /// The clip written for the current region, until it changes.
    written_clip: Option<Clip>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            images: BTreeMap::new(),
            objects: BTreeMap::new(),
            sizes: BTreeMap::new(),
            work: Work::default(),
            dual: false,
            dpi: (96.0, 96.0),
            video_display: true,
            graphics: Graphics::default(),
            stack: Vec::new(),
            written_clip: None,
        }
    }
}

/// The rectangle of a rect data field.
fn rect_f(data: &EmfPlusRectData) -> EmfPlusRectF {
    data.as_rect_f()
}

fn points(data: &EmfPlusPoints) -> Vec<Point> {
    data.as_points_f().iter().map(Point::from).collect()
}

/// The object table index a record names, which is at most 63 in a
/// well-formed metafile and always fits the 8-bit object id.
fn object_index(id: u32) -> Option<u8> {
    u8::try_from(id).ok()
}

impl State {
    /// Records the header's Dual flag and reference device.
    pub fn header(&mut self, record: &EmfPlusHeader) {
        self.set_dual(record.dual);
        self.video_display = record.video_display;
        let dpi = |v: u32| if v == 0 { 96.0 } else { f64::from(v) };
        self.dpi = (dpi(record.logical_dpi_x), dpi(record.logical_dpi_y));
    }

    /// Records whether the metafile is EMF+ Dual, from the EmfPlusHeader.
    pub fn set_dual(&mut self, dual: bool) {
        self.dual = dual;
    }

    /// Stores an EMF+ object for later drawing.
    ///
    /// The EMF+ object table is shared by every object type, so an id
    /// reused by another object replaces what was stored under it. For a
    /// Dual metafile nothing is stored at all: every draw is discarded
    /// there, so decoding the objects would only waste time and memory.
    ///
    /// A metafile image object is not played: its bytes would be played
    /// from inside this player, past the stream validation that callers
    /// run on a metafile before handing it to the converter, and on
    /// targets where a panic aborts that validation is what keeps
    /// hostile input from ending the process. It is skipped with a
    /// message, as is an image attributes or custom line cap object,
    /// which this player does not use.
    pub fn store_object(
        &mut self,
        object_id: u8,
        object: EmfPlusObjectData,
    ) -> Result<(), PlayError> {
        if self.dual {
            return Ok(());
        }

        self.images.remove(&object_id);
        self.objects.remove(&object_id);

        let stored = match object {
            EmfPlusObjectData::Image(image) => {
                if matches!(image.image_data, EmfPlusImageData::Metafile(_)) {
                    info!(%object_id, "EMF+ metafile image object is not played");
                }
                if let Some(decoded) =
                    DecodedBitmap::from_object(EmfPlusObjectData::Image(image))?
                {
                    self.images.insert(object_id, StoredBitmap::from(decoded));
                }

                return Ok(());
            }
            EmfPlusObjectData::Brush(brush) => {
                Object::Brush(Brush::from_object(brush)?)
            }
            EmfPlusObjectData::Pen(pen) => {
                Object::Pen(Box::new(Pen::from_object(*pen)?))
            }
            EmfPlusObjectData::Path(path) => Object::Path(path),
            EmfPlusObjectData::Region(region) => Object::Region(region),
            EmfPlusObjectData::Font(font) => Object::Font(font),
            EmfPlusObjectData::StringFormat(format) => {
                Object::StringFormat(Box::new(format))
            }
            EmfPlusObjectData::ImageAttributes(_)
            | EmfPlusObjectData::CustomLineCap(_) => {
                info!(%object_id, "EMF+ object type is not used for drawing");

                return Ok(());
            }
        };
        self.objects.insert(object_id, stored);

        Ok(())
    }

    /// Keeps that the object `object_id` was read from `bytes` bytes,
    /// which every record naming it goes through again.
    pub fn sized(&mut self, object_id: u8, bytes: usize) {
        self.sizes.insert(object_id, bytes);
    }

    /// The object `id`, its size taken from what is left; `None` when it
    /// is not defined, or the metafile has nothing left to draw with.
    fn object(&self, id: u8) -> Option<&Object> {
        self.used(id).then(|| self.objects.get(&id)).flatten()
    }

    /// Whether there is enough left to go through the object `id` again.
    fn used(&self, id: u8) -> bool {
        self.work.take(self.sizes.get(&id).copied().unwrap_or(0))
    }

    /// The device size of one `unit`, as (x, y) scale factors from that
    /// unit to device pixels (MS-EMFPLUS 2.1.1.32). The display unit is
    /// a pixel on a video display and 1/100 inch on a printer, as GDI+
    /// defines it; the world unit has no size of its own and counts as
    /// a pixel.
    fn unit_factor(&self, unit: UnitType) -> (f64, f64) {
        let (dx, dy) = self.dpi;
        let per_inch = |f: f64| (dx / f, dy / f);

        match unit {
            UnitType::UnitTypeWorld | UnitType::UnitTypePixel => (1.0, 1.0),
            UnitType::UnitTypeDisplay => {
                if self.video_display {
                    (1.0, 1.0)
                } else {
                    per_inch(100.0)
                }
            }
            UnitType::UnitTypePoint => per_inch(72.0),
            UnitType::UnitTypeInch => (dx, dy),
            UnitType::UnitTypeDocument => per_inch(300.0),
            UnitType::UnitTypeMillimeter => per_inch(25.4),
        }
    }

    /// The device length of one `unit` (pen widths, font sizes).
    fn unit_scale(&self, unit: UnitType) -> f64 {
        let (fx, fy) = self.unit_factor(unit);

        (fx * fy).sqrt() * self.graphics.container.length_scale()
    }

    /// The world-to-device matrix: world, then page, then the enclosing
    /// containers.
    fn device(&self) -> Matrix {
        let g = &self.graphics;
        let (fx, fy) = self.unit_factor(g.page_unit);
        let page = Matrix::scale(g.page_scale * fx, g.page_scale * fy);

        g.world.then(&page).then(&g.container)
    }

    fn brush(&self, id: &EmfPlusBrushIdOrColor) -> Option<Brush> {
        match id {
            EmfPlusBrushIdOrColor::Color(c) => Some(Brush::Solid(c.clone())),
            EmfPlusBrushIdOrColor::BrushId(id) => {
                match object_index(*id).and_then(|i| self.object(i)) {
                    Some(Object::Brush(brush)) => Some(brush.clone()),
                    _ => {
                        info!(brush_id = %id, "EMF+ brush object is not defined");

                        None
                    }
                }
            }
        }
    }

    fn pen(&self, id: u32) -> Option<Pen> {
        match object_index(id).and_then(|i| self.object(i)) {
            Some(Object::Pen(pen)) => Some((**pen).clone()),
            _ => {
                info!(pen_id = %id, "EMF+ pen object is not defined");

                None
            }
        }
    }

    fn path(&self, id: u8) -> Option<Outline> {
        match self.object(id) {
            Some(Object::Path(path)) => Some(path_outline(path)),
            _ => {
                info!(path_id = %id, "EMF+ path object is not defined");

                None
            }
        }
    }

    /// The clip for what is drawn now, writing its definitions the first
    /// time it is used after a change.
    fn clip(&mut self, defs: &mut Vec<Node>) -> Clip {
        if let Some(clip) = &self.written_clip {
            return clip.clone();
        }

        let clip = clip::emit(&self.graphics.clip, defs);
        self.written_clip = Some(clip.clone());

        clip
    }

    /// Takes the clip `region`, which is gone through again by the
    /// records that combine, move or save it.
    fn set_clip(&mut self, region: Region) {
        self.work.take(region.weight());
        self.graphics.clip = region;
        self.written_clip = None;
    }

    /// `node` limited to the current clip, as the elements to push.
    fn clipped(&mut self, node: Node, defs: &mut Vec<Node>) -> Vec<Node> {
        self.clip(defs).wrap(node).into_iter().collect()
    }

    /// The world-space `outline` filled with the brush `brush_id`.
    fn fill(
        &mut self,
        outline: &Outline,
        brush_id: &EmfPlusBrushIdOrColor,
        fill_rule: &str,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let device = self.device();
        let Some(brush) = self.brush(brush_id) else {
            return vec![];
        };
        let Some(d) = outline.transform(&device).to_data() else {
            return vec![];
        };
        let Some(paint) = brush.paint(&device, defs) else {
            return vec![];
        };
        let node = paint
            .apply(Node::new("path").set("d", d), "fill")
            .set("fill-rule", fill_rule);

        self.clipped(node, defs)
    }

    /// The world-space `outline` stroked with the pen `pen_id`.
    fn stroke(
        &mut self,
        outline: &Outline,
        pen_id: u32,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let Some(pen) = self.pen(pen_id) else {
            return vec![];
        };

        self.stroke_with(&pen, outline, defs)
    }

    fn stroke_with(
        &mut self,
        pen: &Pen,
        outline: &Outline,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        let device = self.device();
        let Some(d) = outline.transform(&device).to_data() else {
            return vec![];
        };
        let unit_scale = self.unit_scale(pen.unit());
        let Some(node) = pen.stroke(
            Node::new("path").set("d", d),
            &device,
            unit_scale,
            defs,
        ) else {
            return vec![];
        };

        self.clipped(node, defs)
    }

    /// `r` shrunk by half the pen's width on each side when the pen is
    /// inset, so that the stroke lies inside the figure as GDI+ draws an
    /// inset pen on a closed figure. Open figures and the other
    /// alignments stroke centred.
    fn inset_rect(&self, pen: &Pen, r: EmfPlusRectF) -> EmfPlusRectF {
        if !pen.is_inset() {
            return r;
        }
        let device = self.device();
        let scale = device.length_scale();
        if scale <= 0.0 || !scale.is_finite() {
            return r;
        }
        let half = (pen.device_width(&device, self.unit_scale(pen.unit()))
            / scale
            / 2.0) as f32;

        EmfPlusRectF {
            x: r.x + half,
            y: r.y + half,
            width: (r.width - 2.0 * half).max(0.0),
            height: (r.height - 2.0 * half).max(0.0),
        }
    }
}

/// A stored bitmap, already encoded as the data URL an SVG image
/// element consumes.
#[derive(Clone, Debug)]
pub(super) struct StoredBitmap {
    width: i32,
    height: i32,
    href: String,
}

impl From<DecodedBitmap> for StoredBitmap {
    fn from(decoded: DecodedBitmap) -> Self {
        Self {
            width: decoded.width,
            height: decoded.height,
            href: decoded.bmp.as_data_url(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        converter::emf_plus::bitmap::test_support::bitmap_object,
        parser::emf_plus::{PixelFormat, RecordType, objects::EmfPlusRectData},
    };

    fn draw_image_record(
        object_id: u8,
        src_unit: UnitType,
    ) -> EmfPlusDrawImage {
        EmfPlusDrawImage {
            record_type: RecordType::EmfPlusDrawImage,
            flags: u16::from(object_id),
            object_id,
            size: 0x34,
            data_size: crate::parser::Size::from(0x28_u32),
            image_attributes_id: 0,
            src_unit,
            src_rect: EmfPlusRectF { x: 1.0, y: 2.0, width: 3.0, height: 4.0 },
            rect_data: EmfPlusRectData::Float(EmfPlusRectF {
                x: 5.0,
                y: 6.0,
                width: 7.0,
                height: 8.0,
            }),
        }
    }

    #[test]
    fn stores_the_bitmap_dimensions_and_href() {
        let mut state = State::default();
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat32bppARGB))
            .unwrap();

        let bitmap = state.images.get(&3).unwrap();

        assert_eq!((bitmap.width, bitmap.height), (2, 1));
        assert!(bitmap.href.starts_with("data:image/bmp;base64,"));
    }

    #[test]
    fn skips_storing_for_dual_metafiles() {
        let mut state = State::default();
        state.set_dual(true);
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat32bppARGB))
            .unwrap();

        assert!(state.images.is_empty());
    }

    #[test]
    fn evicts_the_stale_image_when_an_object_id_is_reused() {
        let mut state = State::default();
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat32bppARGB))
            .unwrap();
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat24bppRGB))
            .unwrap();

        assert!(state.images.is_empty());
    }

    #[test]
    fn resolves_a_draw_image_against_a_stored_object() {
        let mut state = State::default();
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat32bppARGB))
            .unwrap();

        let draw = state
            .resolve_draw_image(&draw_image_record(3, UnitType::UnitTypePixel))
            .unwrap();

        assert_eq!((draw.image_width, draw.image_height), (2, 1));
        assert!(draw.href.starts_with("data:image/bmp;base64,"));
        assert_eq!(draw.source, EmfPlusRectF {
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
        });
        assert_eq!(draw.destination, EmfPlusRectF {
            x: 5.0,
            y: 6.0,
            width: 7.0,
            height: 8.0,
        });
    }

    #[test]
    fn suppresses_draws_for_dual_metafiles() {
        let mut state = State::default();
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat32bppARGB))
            .unwrap();
        state.set_dual(true);

        assert!(
            state
                .resolve_draw_image(&draw_image_record(
                    3,
                    UnitType::UnitTypePixel,
                ))
                .is_none()
        );
    }

    #[test]
    fn skips_draws_for_unknown_object_ids() {
        let state = State::default();

        assert!(
            state
                .resolve_draw_image(&draw_image_record(
                    3,
                    UnitType::UnitTypePixel,
                ))
                .is_none()
        );
    }

    #[test]
    fn skips_draws_with_unsupported_source_units() {
        let mut state = State::default();
        state
            .store_object(3, bitmap_object(PixelFormat::PixelFormat32bppARGB))
            .unwrap();

        assert!(
            state
                .resolve_draw_image(&draw_image_record(
                    3,
                    UnitType::UnitTypeWorld,
                ))
                .is_none()
        );
    }
}
