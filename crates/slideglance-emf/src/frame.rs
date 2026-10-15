//! The box an EMF's picture is drawn in, as `PowerPoint` maps it.
//!
//! `PowerPoint` 16.113 for Mac lays the metafile's frame (`rclFrame`, in
//! 0.01 mm) on the picture's box. The frame in the reference device's pixels
//! is the frame's millimetres times the pixels per millimetre the header
//! states (`szlDevice` over `szlMillimeters`), and the device rectangle laid
//! on the box reaches one pixel past its right and bottom edges, as GDI's
//! inclusive rectangles do. A probe metafile of 500 x 300 pixels over
//! 132 x 79 mm with a frame of 132.29 x 79.38 mm drew its lines 302.44 device
//! pixels to the picture's height (301.44 + 1) and 502.1 to its width
//! (501.1 + 1); the VRT fixture's rectangle of 10 to 90 device pixels, in a
//! frame of 203.5 device pixels drawn 400 px wide, ends at 296 px
//! (`testing/powerpoint-probes/emf-pen`). `emf-core` writes the bounds
//! (`rclBounds`) as the document's view box instead.
//!
//! The picture's own size, where nothing else gives it one, is the frame at
//! 96 dpi.

/// `EMR_HEADER`.
const EMR_HEADER: u32 = 1;
/// Pixels at 96 dpi in 0.01 mm.
const PX_PER_HUNDREDTH_MM: f64 = 96.0 / 2540.0;

/// The view box and size of the picture `bytes` draws, from its header:
/// `[x, y, width, height]` in device pixels and `(width, height)` in px.
/// `None` for a stream that is no EMF or whose header states no frame,
/// device or millimetres to map with.
fn frame_box(bytes: &[u8]) -> Option<([f64; 4], (f64, f64))> {
    if u32_at(bytes, 0)? != EMR_HEADER {
        return None;
    }
    let [left, top, right, bottom] = [24, 28, 32, 36].map(|at| i32_at(bytes, at));
    let (left, top, right, bottom) = (left?, top?, right?, bottom?);
    let device = (i32_at(bytes, 72)?, i32_at(bytes, 76)?);
    let millimetres = (i32_at(bytes, 80)?, i32_at(bytes, 84)?);
    if right <= left || bottom <= top || device.0 <= 0 || device.1 <= 0 {
        return None;
    }
    if millimetres.0 <= 0 || millimetres.1 <= 0 {
        return None;
    }
    // Device pixels per 0.01 mm.
    let per_x = f64::from(device.0) / (f64::from(millimetres.0) * 100.0);
    let per_y = f64::from(device.1) / (f64::from(millimetres.1) * 100.0);
    let width = f64::from(right) - f64::from(left);
    let height = f64::from(bottom) - f64::from(top);
    let view = [
        f64::from(left) * per_x,
        f64::from(top) * per_y,
        width * per_x + 1.0,
        height * per_y + 1.0,
    ];
    Some((
        view,
        (width * PX_PER_HUNDREDTH_MM, height * PX_PER_HUNDREDTH_MM),
    ))
}

/// `svg`, the document `emf-core` played `bytes` to, with its root's view box
/// and size set to the frame's ([`frame_box`]). A document whose root is not
/// the `<svg viewBox="...">` start tag `emf-core` writes, or a metafile with
/// no frame to map with, is returned as it is.
pub(crate) fn fit_to_frame(bytes: &[u8], svg: Vec<u8>) -> Vec<u8> {
    let Some((view, (width, height))) = frame_box(bytes) else {
        return svg;
    };
    let Ok(text) = std::str::from_utf8(&svg) else {
        return svg;
    };
    let Some(root) = text.strip_prefix("<svg viewBox=\"") else {
        return svg;
    };
    let Some(end) = root.find('"') else {
        return svg;
    };
    let [x, y, w, h] = view;
    let mut out = format!("<svg width=\"{width}\" height=\"{height}\" viewBox=\"{x} {y} {w} {h}\"");
    out.push_str(&root[end + 1..]);
    out.into_bytes()
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes(word.try_into().ok()?))
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    let word = bytes.get(at..at + 4)?;
    Some(i32::from_le_bytes(word.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 88-byte header of an EMF with `frame` (0.01 mm), `device` pixels
    /// over `millimetres`.
    fn header(frame: [i32; 4], device: (i32, i32), millimetres: (i32, i32)) -> Vec<u8> {
        let mut out = Vec::new();
        for word in [EMR_HEADER, 88] {
            out.extend_from_slice(&word.to_le_bytes());
        }
        for v in [0, 0, device.0 - 1, device.1 - 1] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in frame {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.resize(72, 0);
        for v in [device.0, device.1, millimetres.0, millimetres.1] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// The VRT fixture's header: 200 x 120 pixels over 52 x 31 mm, a frame
    /// of 52.92 x 31.75 mm. Its rectangle from device x 10 to 90, drawn in a
    /// picture 400 px wide, ends at 296 px in `PowerPoint`'s render: 90 of
    /// the 204.5 device pixels the box holds.
    #[test]
    fn the_frame_in_device_pixels_reaches_one_past_its_edge() {
        let bytes = header([0, 0, 5292, 3175], (200, 120), (52, 31));
        let (view, size) = frame_box(&bytes).expect("a frame");
        assert!(
            (view[2] - (5292.0 * 200.0 / 5200.0 + 1.0)).abs() < 1e-9,
            "{view:?}"
        );
        assert!(
            (view[3] - (3175.0 * 120.0 / 3100.0 + 1.0)).abs() < 1e-9,
            "{view:?}"
        );
        let right = 120.0 + 90.0 * 400.0 / view[2];
        assert!((right - 296.0).abs() < 0.5, "{right}");
        assert!(
            (size.0 - 200.0).abs() < 0.02 && (size.1 - 120.0).abs() < 0.02,
            "{size:?}"
        );
        // The probe's 500 x 300 pixels over 132 x 79 mm in a frame of
        // 132.29 x 79.38 mm: 302.44 device pixels to the height.
        let probe = header([0, 0, 13229, 7938], (500, 300), (132, 79));
        let (view, _) = frame_box(&probe).expect("a frame");
        assert!((view[3] - 302.44).abs() < 0.01, "{view:?}");
    }

    #[test]
    fn the_root_takes_the_frame_box_and_keeps_the_rest() {
        let bytes = header([0, 0, 5292, 3175], (200, 120), (52, 31));
        let svg =
            b"<svg viewBox=\"0 0 199 119\" xmlns=\"http://www.w3.org/2000/svg\"><rect/></svg>"
                .to_vec();
        let out = String::from_utf8(fit_to_frame(&bytes, svg)).expect("UTF-8");
        assert!(
            out.starts_with("<svg width=\"200.01259842519684\" height=\"120\" "),
            "{out}"
        );
        assert!(
            out.contains("viewBox=\"0 0 204.53846153846155 123.90322580645162\""),
            "{out}"
        );
        assert!(
            out.ends_with(" xmlns=\"http://www.w3.org/2000/svg\"><rect/></svg>"),
            "{out}"
        );
    }

    #[test]
    fn a_header_with_nothing_to_map_with_leaves_the_document() {
        let svg = b"<svg viewBox=\"0 0 9 9\"></svg>".to_vec();
        for bytes in [
            header([0, 0, 5292, 3175], (200, 120), (0, 31)),
            header([10, 0, 10, 3175], (200, 120), (52, 31)),
            header([0, 0, 5292, 3175], (0, 120), (52, 31)),
            b"not a metafile".to_vec(),
        ] {
            assert_eq!(fit_to_frame(&bytes, svg.clone()), svg);
        }
    }
}
