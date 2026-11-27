//! Where an element is placed: the map an `a:xfrm` writes, a group's child
//! space, and the box a fill laid upright in a turned frame covers.
//!
//! The map of an `a:xfrm` is the offset, the turn about the box's centre,
//! and the flip that mirrors the element inside its own box, in that order
//! (SlideGlance 1's `transform.rs` and `affine.rs`).

use slideglance_draw::Affine;
use typecore_model::schema::a;

use crate::units::{degrees, emu_px};

/// An element's box on its parent's space, in pixels and degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Clockwise, in degrees.
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Frame {
    /// The frame an `a:xfrm` states; an absent offset or extent is zero.
    pub fn of(xfrm: &a::Transform2D) -> Self {
        let off = xfrm.off.as_deref();
        let ext = xfrm.ext.as_deref();
        Self {
            x: emu_px(off.and_then(|o| o.x)),
            y: emu_px(off.and_then(|o| o.y)),
            w: emu_px(ext.and_then(|e| e.cx)),
            h: emu_px(ext.and_then(|e| e.cy)),
            rotation: degrees(xfrm.rot),
            flip_h: xfrm.flip_h.unwrap_or(false),
            flip_v: xfrm.flip_v.unwrap_or(false),
        }
    }

    /// The frame a group's `a:xfrm` states.
    pub fn of_group(xfrm: &a::GroupTransform2D) -> Self {
        let off = xfrm.off.as_deref();
        let ext = xfrm.ext.as_deref();
        Self {
            x: emu_px(off.and_then(|o| o.x)),
            y: emu_px(off.and_then(|o| o.y)),
            w: emu_px(ext.and_then(|e| e.cx)),
            h: emu_px(ext.and_then(|e| e.cy)),
            rotation: degrees(xfrm.rot),
            flip_h: xfrm.flip_h.unwrap_or(false),
            flip_v: xfrm.flip_v.unwrap_or(false),
        }
    }

    /// The map from the element's own box to its parent's space.
    pub fn affine(&self) -> Affine {
        let mut at = Affine::translate(self.x, self.y);
        if self.rotation != 0.0 {
            at = at.then(Affine::rotate(self.rotation, self.w / 2.0, self.h / 2.0));
        }
        at.then(self.flip())
    }

    /// The flip that mirrors the element inside its own box; the identity
    /// when it flips neither way.
    pub fn flip(&self) -> Affine {
        if !self.flip_h && !self.flip_v {
            return Affine::IDENTITY;
        }
        let (sx, sy) = (
            if self.flip_h { -1.0 } else { 1.0 },
            if self.flip_v { -1.0 } else { 1.0 },
        );
        let (tx, ty) = (
            if self.flip_h { self.w } else { 0.0 },
            if self.flip_v { self.h } else { 0.0 },
        );
        Affine::translate(tx, ty).then(Affine::scale(sx, sy))
    }
}

/// The map from a group's child space into its own box: the scale of its
/// `chExt` to `ext` ratio and the move to its `chOff`. A zero child extent
/// scales by one.
pub fn child_space(xfrm: &a::GroupTransform2D) -> Affine {
    let frame = Frame::of_group(xfrm);
    let ch_off = xfrm.ch_off.as_deref();
    let ch_ext = xfrm.ch_ext.as_deref();
    let ch_w = emu_px(ch_ext.and_then(|e| e.cx));
    let ch_h = emu_px(ch_ext.and_then(|e| e.cy));
    Affine::scale(
        if ch_w == 0.0 { 1.0 } else { frame.w / ch_w },
        if ch_h == 0.0 { 1.0 } else { frame.h / ch_h },
    )
    .then(Affine::translate(
        -emu_px(ch_off.and_then(|o| o.x)),
        -emu_px(ch_off.and_then(|o| o.y)),
    ))
}

/// `at` with each term rounded to a millionth, as SlideGlance 1 wrote a map
/// built by composing others: its float noise lies far below that, and a
/// node moved by whole units keeps the map it had, shifted.
pub fn quantized(at: Affine) -> Affine {
    Affine::new(at.matrix().map(|v| (v * 1e6).round() / 1e6 + 0.0))
}

/// The box covering a `w` by `h` frame turned `rotation` degrees about its
/// centre, in the frame's own coordinates: `(x, y, width, height)`. A fill
/// that stays upright in a turned frame (`rotWithShape="0"`) is laid over
/// this box and turned back with [`counter_rotation`].
pub fn covering_box(rotation: f64, w: f64, h: f64) -> (f64, f64, f64, f64) {
    let (sin, cos) = libm::sincos(rotation.to_radians());
    let width = (w * cos).abs() + (h * sin).abs();
    let height = (w * sin).abs() + (h * cos).abs();
    ((w - width) / 2.0, (h - height) / 2.0, width, height)
}

/// The turn back about a `w` by `h` frame's centre that undoes its
/// `rotation`.
pub fn counter_rotation(rotation: f64, w: f64, h: f64) -> Affine {
    Affine::rotate(-rotation, w / 2.0, h / 2.0)
}

/// The map laying a picture that fills a `w` by `h` frame upright over the
/// box covering the turned frame: turned back, moved to the covering box
/// and stretched to it.
pub fn upright_picture(rotation: f64, w: f64, h: f64) -> Affine {
    let (x, y, width, height) = covering_box(rotation, w, h);
    counter_rotation(rotation, w, h)
        .then(Affine::translate(x, y))
        .then(Affine::scale(width / w, height / h))
}

#[cfg(test)]
mod tests {
    use slideglance_draw::Point;
    use slideglance_ooxml::value::{Angle, Emu};

    use super::*;

    fn xfrm(x: i64, y: i64, cx: i64, cy: i64) -> a::Transform2D {
        a::Transform2D {
            off: Some(Box::new(a::Point2D {
                x: Some(Emu(x)),
                y: Some(Emu(y)),
                ..a::Point2D::default()
            })),
            ext: Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(cx)),
                cy: Some(Emu(cy)),
                ..a::PositiveSize2D::default()
            })),
            ..a::Transform2D::default()
        }
    }

    fn close(at: Affine, expected: [f64; 6]) -> bool {
        at.matrix()
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-9)
    }

    #[test]
    fn translate_only_when_no_rotation_or_flip() {
        let frame = Frame::of(&xfrm(914_400, 914_400, 914_400, 914_400));
        assert_eq!(frame.affine(), Affine::translate(96.0, 96.0));
    }

    #[test]
    fn translate_zero_for_zero_offsets() {
        assert_eq!(
            Frame::of(&xfrm(0, 0, 914_400, 914_400)).affine(),
            Affine::IDENTITY
        );
    }

    #[test]
    fn translate_plus_rotate_turns_about_the_centre() {
        let mut t = xfrm(914_400, 0, 1_828_800, 914_400);
        t.rot = Some(Angle(5_400_000));
        let at = Frame::of(&t).affine();
        // The box's centre (96, 48) stays where the move puts it.
        let centre = at.apply(Point::new(96.0, 48.0));
        assert!((centre.x - 192.0).abs() < 1e-9 && (centre.y - 48.0).abs() < 1e-9);
        // The top-left corner swings a quarter turn clockwise.
        let corner = at.apply(Point::new(0.0, 0.0));
        assert!((corner.x - 240.0).abs() < 1e-9 && (corner.y + 48.0).abs() < 1e-9);
    }

    #[test]
    fn omits_rotate_when_zero() {
        let mut t = xfrm(0, 0, 914_400, 914_400);
        t.rot = Some(Angle(0));
        assert_eq!(Frame::of(&t).affine(), Affine::IDENTITY);
    }

    #[test]
    fn handles_negative_and_full_turns() {
        let mut t = xfrm(0, 0, 914_400, 914_400);
        t.rot = Some(Angle(-5_400_000));
        assert!(close(
            Frame::of(&t).affine(),
            Affine::rotate(-90.0, 48.0, 48.0).matrix()
        ));
        t.rot = Some(Angle(21_600_000));
        assert!(close(Frame::of(&t).affine(), Affine::IDENTITY.matrix()));
    }

    #[test]
    fn flip_h_mirrors_inside_the_box() {
        let mut t = xfrm(0, 0, 914_400, 457_200);
        t.flip_h = Some(true);
        assert!(close(
            Frame::of(&t).affine(),
            [-1.0, 0.0, 0.0, 1.0, 96.0, 0.0]
        ));
    }

    #[test]
    fn flip_v_mirrors_inside_the_box() {
        let mut t = xfrm(0, 0, 914_400, 457_200);
        t.flip_v = Some(true);
        assert!(close(
            Frame::of(&t).affine(),
            [1.0, 0.0, 0.0, -1.0, 0.0, 48.0]
        ));
    }

    #[test]
    fn both_flips_turn_the_box_half_way() {
        let mut t = xfrm(0, 0, 914_400, 457_200);
        t.flip_h = Some(true);
        t.flip_v = Some(true);
        assert!(close(
            Frame::of(&t).affine(),
            [-1.0, 0.0, 0.0, -1.0, 96.0, 48.0]
        ));
    }

    #[test]
    fn a_turn_comes_before_the_flip() {
        let mut t = xfrm(0, 0, 914_400, 457_200);
        t.rot = Some(Angle(1_800_000));
        t.flip_h = Some(true);
        let expected = Affine::rotate(30.0, 48.0, 24.0)
            .then(Affine::translate(96.0, 0.0))
            .then(Affine::scale(-1.0, 1.0));
        assert!(close(Frame::of(&t).affine(), expected.matrix()));
    }

    #[test]
    fn a_group_scales_its_child_space_to_its_box() {
        let g = a::GroupTransform2D {
            ext: Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(1_828_800)),
                cy: Some(Emu(914_400)),
                ..a::PositiveSize2D::default()
            })),
            ch_off: Some(Box::new(a::Point2D {
                x: Some(Emu(914_400)),
                y: Some(Emu(0)),
                ..a::Point2D::default()
            })),
            ch_ext: Some(Box::new(a::PositiveSize2D {
                cx: Some(Emu(914_400)),
                cy: Some(Emu(0)),
                ..a::PositiveSize2D::default()
            })),
            ..a::GroupTransform2D::default()
        };
        // Twice as wide, a zero child height scaling by one, moved back by chOff.
        assert!(close(child_space(&g), [2.0, 0.0, 0.0, 1.0, -192.0, 0.0]));
    }

    #[test]
    fn the_quantized_map_ignores_float_noise() {
        let a = Affine::scale(1.0, 1.0).then(Affine::translate(-0.200_000_000_000_045, 0.0));
        let b = Affine::scale(1.0, 1.0).then(Affine::translate(-0.199_999_999_999_93, 0.0));
        assert_eq!(quantized(a), quantized(b));
        assert_eq!(quantized(a), Affine::translate(-0.2, 0.0));
    }

    #[test]
    fn an_unturned_frame_is_its_own_covering_box() {
        assert_eq!(covering_box(0.0, 200.0, 100.0), (0.0, 0.0, 200.0, 100.0));
    }

    #[test]
    fn a_frame_turned_a_right_angle_is_covered_by_its_transpose() {
        let (x, y, width, height) = covering_box(90.0, 200.0, 100.0);
        assert!((width - 100.0).abs() < 1e-9 && (height - 200.0).abs() < 1e-9);
        assert!((x - 50.0).abs() < 1e-9 && (y + 50.0).abs() < 1e-9);
    }

    #[test]
    fn the_counter_rotation_turns_back_about_the_centre() {
        assert_eq!(
            counter_rotation(30.0, 200.0, 100.0),
            Affine::rotate(-30.0, 100.0, 50.0)
        );
    }

    /// FNV-1a over the bits of `values`.
    fn fnv(values: impl IntoIterator<Item = f64>) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for v in values {
            for byte in v.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    #[test]
    fn a_turned_frames_box_and_picture_take_libms_bits() {
        // Angles where macOS's own math library and libm give other bits (the sine
        // of 26 degrees, the cosine of 33.1, the tangent of 1.1): a call that went
        // back to std's float methods fails the pin here. The proof that every
        // target computes the same bits is the consistency run (testing/consistency).
        let mut values = Vec::new();
        for degrees in [26.0, 33.1, 19.2, 1.1] {
            let (x, y, w, h) = covering_box(degrees, 120.0, 45.0);
            values.extend([x, y, w, h]);
            values.extend(upright_picture(degrees, 120.0, 45.0).matrix());
        }
        assert_eq!(
            fnv(values),
            0xa88f17b924f21c76,
            "the turned frame's bits moved"
        );
    }
}
