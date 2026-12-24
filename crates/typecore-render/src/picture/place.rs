//! Where a stretched picture's pixels land in its frame.

use typecore_draw::{DrawError, ImageData, ImageId, Picture, Rect};

use crate::spec::fill::RelRect;

/// The picture stretched into a `w` by `h` frame: the whole picture lies on
/// `placed` (`(x, y, width, height)` in shares of the frame, reaching past
/// the fill rectangle by what the crop cut off), and what is drawn of it is
/// the part inside the fill rectangle, as a source rectangle of the image's
/// pixels mapped onto that part's box. `None` where nothing of the picture
/// lies in the fill rectangle.
///
/// Mapping the kept pixels rather than cutting the whole picture with a
/// clip draws the same pixels and leaves no clip edge to anti-alias.
pub(super) fn stretched(
    image: ImageId,
    data: &ImageData,
    placed: (f64, f64, f64, f64),
    fill_rect: Option<&RelRect>,
    w: f64,
    h: f64,
) -> Result<Option<Picture>, DrawError> {
    let none = RelRect::default();
    let fr = fill_rect.unwrap_or(&none);
    let (px, py, pw, ph) = placed;
    if !(pw > 0.0 && ph > 0.0 && pw.is_finite() && ph.is_finite()) {
        return Ok(None);
    }
    // The kept part along one axis, in shares of the frame.
    let kept = |start: f64, span: f64, near: f64, far: f64| {
        let from = start.max(near);
        let to = (start + span).min(1.0 - far);
        (to > from).then_some((from, to))
    };
    let (Some((x0, x1)), Some((y0, y1))) = (
        kept(px, pw, fr.left, fr.right),
        kept(py, ph, fr.top, fr.bottom),
    ) else {
        return Ok(None);
    };
    let (iw, ih) = (f64::from(data.width), f64::from(data.height));
    // The kept pixels along one axis; rounding takes none past the image's last.
    let pixels = |from: f64, to: f64, start: f64, span: f64, count: f64| {
        let first = ((from - start) / span * count).clamp(0.0, count);
        (first, ((to - from) / span * count).min(count - first))
    };
    let (sx, sw) = pixels(x0, x1, px, pw, iw);
    let (sy, sh) = pixels(y0, y1, py, ph, ih);
    let source = Rect::new(sx, sy, sw, sh);
    let whole = Rect::new(0.0, 0.0, iw, ih);
    let dest = Rect::new(x0 * w, y0 * h, (x1 - x0) * w, (y1 - y0) * h);
    if !dest.has_area() || !source.has_area() {
        return Ok(None);
    }
    let source = (!same(source, whole)).then_some(source);
    Picture::new(image, dest, source).map(Some)
}

/// True when two rectangles agree to a billionth of a pixel.
fn same(a: Rect, b: Rect) -> bool {
    let near = |u: f64, v: f64| (u - v).abs() < 1e-9;
    near(a.x, b.x) && near(a.y, b.y) && near(a.width, b.width) && near(a.height, b.height)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_draw::{DisplayList, ImageFormat};

    use super::*;
    use crate::fill::picture::stretched_picture_box;

    fn image() -> (ImageId, ImageData) {
        let data = ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(&b"p"[..]),
            width: 100,
            height: 50,
        };
        let mut list = DisplayList::new(10.0, 10.0).expect("a list");
        (list.add_image(data.clone()).expect("an id"), data)
    }

    fn rel(left: f64, top: f64, right: f64, bottom: f64) -> RelRect {
        RelRect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn laid(crop: Option<RelRect>, fill: Option<RelRect>) -> Option<Picture> {
        let (id, data) = image();
        let placed = stretched_picture_box(crop.as_ref(), fill.as_ref());
        stretched(id, &data, placed, fill.as_ref(), 200.0, 100.0).expect("valid")
    }

    #[test]
    fn a_plain_picture_fills_its_frame_with_every_pixel() {
        let p = laid(None, None).expect("a picture");
        assert_eq!(p.dest(), Rect::new(0.0, 0.0, 200.0, 100.0));
        assert_eq!(p.source(), None);
    }

    #[test]
    fn a_crop_draws_the_kept_pixels_over_the_fill_rectangle() {
        // A quarter cut from each side: the middle half of the pixels fills
        // the frame.
        let p = laid(Some(rel(0.25, 0.25, 0.25, 0.25)), None).expect("a picture");
        assert_eq!(p.dest(), Rect::new(0.0, 0.0, 200.0, 100.0));
        assert_eq!(p.source(), Some(Rect::new(25.0, 12.5, 50.0, 25.0)));
    }

    #[test]
    fn a_fill_rectangle_insets_the_picture() {
        let p = laid(None, Some(rel(0.1, 0.0, 0.0, 0.2))).expect("a picture");
        assert_eq!(p.dest(), Rect::new(20.0, 0.0, 180.0, 80.0));
        assert_eq!(p.source(), None);
    }

    #[test]
    fn a_negative_crop_shrinks_the_picture_inside_its_fill_rectangle() {
        // Cropping -25 % on the left lays the whole picture on the right
        // four fifths of the frame.
        let p = laid(Some(rel(-0.25, 0.0, 0.0, 0.0)), None).expect("a picture");
        assert_eq!(p.dest(), Rect::new(40.0, 0.0, 160.0, 100.0));
        assert_eq!(p.source(), None);
    }

    #[test]
    fn a_crop_of_any_size_keeps_pixels_the_image_has() {
        let (_, data) = image();
        let whole = Rect::new(0.0, 0.0, f64::from(data.width), f64::from(data.height));
        for cut in (1..1000).map(|n| f64::from(n) / 1000.0) {
            for crop in [rel(cut, cut, 0.0, 0.0), rel(cut, cut, -cut, -cut)] {
                let p = laid(Some(crop), None).expect("a picture");
                assert!(whole.contains_rect(p.source_in(&data)), "{cut}: {p:?}");
            }
        }
    }

    #[test]
    fn a_crop_cutting_everything_draws_nothing() {
        let (id, data) = image();
        assert!(
            stretched(id, &data, (2.0, 0.0, 1.0, 1.0), None, 200.0, 100.0)
                .expect("valid")
                .is_none()
        );
    }
}
