//! Where a page paints a shading through a clip path: the shape
//! PowerPoint's Quartz export gives gradient-filled text, whose glyphs it
//! writes as outlines (`m`/`l`/`c` … `W n`) and fills with `sh`, so the
//! page shows the text with no text operator to read it from.
//!
//! The reader keeps the device-space bounds of the path under
//! construction and of the clip in force; `sh` under a clip records that
//! clip's bounds. Only bounds are kept: whether a clip is a run of glyph
//! outlines or a gradient-filled rectangle is not decided here.

use crate::text_state::{Matrix, apply};

/// A region of a page a shading was painted through: the bounds of the
/// clip in force at the `sh`, at 96 dpi from the media box's top-left
/// corner (CSS pixels, y down), the space [`crate::Glyph::x_px`] is in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadedClip {
    /// Left edge, px.
    pub left: f64,
    /// Top edge, px.
    pub top: f64,
    /// Right edge, px.
    pub right: f64,
    /// Bottom edge, px.
    pub bottom: f64,
}

impl ShadedClip {
    /// Whether `(x, y)` (px) lies inside the region, edges included.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        (self.left..=self.right).contains(&x) && (self.top..=self.bottom).contains(&y)
    }
}

/// Device-space bounds `[x0 y0 x1 y1]`, points, y up.
pub(crate) type Bounds = [f64; 4];

/// The path under construction: the bounds of its points in device
/// space, and whether `W`/`W*` asked for it to become the clip.
#[derive(Debug, Default)]
pub(crate) struct Path {
    bounds: Option<Bounds>,
    clip_pending: bool,
}

impl Path {
    /// A point of the path, in user space under `ctm`.
    pub(crate) fn point(&mut self, ctm: &Matrix, x: f64, y: f64) {
        let (dx, dy) = apply(ctm, x, y);
        self.bounds = Some(match self.bounds {
            None => [dx, dy, dx, dy],
            Some([x0, y0, x1, y1]) => [x0.min(dx), y0.min(dy), x1.max(dx), y1.max(dy)],
        });
    }

    /// A rectangle `re`: its four corners.
    pub(crate) fn rectangle(&mut self, ctm: &Matrix, x: f64, y: f64, w: f64, h: f64) {
        for (px, py) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
            self.point(ctm, px, py);
        }
    }

    /// `W` or `W*`: the path becomes the clip when it is ended.
    pub(crate) fn clip(&mut self) {
        self.clip_pending = true;
    }

    /// A path-ending operator (`n`, a fill or a stroke): the clip in
    /// force afterwards, narrowed by the path when `W` preceded it.
    pub(crate) fn end(&mut self, clip: Option<Bounds>) -> Option<Bounds> {
        let path = std::mem::take(self);
        if !path.clip_pending {
            return clip;
        }
        let Some(own) = path.bounds else {
            return clip;
        };
        Some(match clip {
            None => own,
            Some([x0, y0, x1, y1]) => [
                x0.max(own[0]),
                y0.max(own[1]),
                x1.min(own[2]),
                y1.min(own[3]),
            ],
        })
    }
}

/// `bounds` (device points, y up) as a region at 96 dpi from the top-left
/// of `media_box`.
pub(crate) fn shaded_clip(bounds: Bounds, media_box: &[f64; 4], px_per_pt: f64) -> ShadedClip {
    ShadedClip {
        left: (bounds[0] - media_box[0]) * px_per_pt,
        top: (media_box[3] - bounds[3]) * px_per_pt,
        right: (bounds[2] - media_box[0]) * px_per_pt,
        bottom: (media_box[3] - bounds[1]) * px_per_pt,
    }
}
