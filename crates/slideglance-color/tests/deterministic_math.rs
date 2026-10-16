//! The sRGB curves pinned to the bits `libm`'s `pow` gives, at values where
//! macOS's own math library gives others. A call that went back to std's
//! `powf` changes them on this platform and fails the pin. The proof that
//! every target computes the same bits is the consistency run
//! (`testing/consistency`).

use slideglance_color::{srgb_decode, srgb_encode};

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
fn the_srgb_curves_take_libms_bits() {
    let values: Vec<f64> = (1..=255)
        .map(|i| f64::from(i) / 255.0)
        .flat_map(|v| [srgb_decode(v), srgb_encode(v)])
        .collect();
    assert_eq!(
        fnv(values),
        0x62ea0eb2a064f323,
        "the sRGB curves' bits moved"
    );
}
