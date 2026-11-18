//! Sharpening and softening the largest picture the read limits admit stays within the bytes
//! and the time stated for it, and a picture past the bytes is refused before anything is
//! allocated (`slideglance_image::corrections::WORK_BUDGET`).

use std::time::{Duration, Instant};

use slideglance_image::corrections::{
    CorrectError, Corrections, Refusal, WORK_BUDGET, correct_pixels,
};
use slideglance_image::{MAX_PIXELS, Pixels, Samples};

#[global_allocator]
static ALLOCATOR: slideglance_alloc_count::Counting = slideglance_alloc_count::Counting;

/// The most one correction of the largest picture may take, generously: the crate is built
/// optimized in tests, and a correction there takes seconds.
const TIME_LIMIT: Duration = Duration::from_secs(120);

/// An opaque picture of `w` by `h` pixels of ramps and noise.
fn picture(w: u32, h: u32) -> Pixels {
    let mut seed: u32 = 7;
    let mut samples = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let n = (seed >> 24) as u8 & 15;
            samples.extend_from_slice(&[
                ((x * 255 / w) as u8).wrapping_add(n),
                ((y * 255 / h) as u8).wrapping_add(n),
                n * 16,
                255,
            ]);
        }
    }
    Pixels {
        width: w,
        height: h,
        samples: Samples::Eight(samples),
    }
}

/// Sharpen 100 % and soften -100 % of a picture at the pixel budget hold at most the budget
/// beside the picture and the pixels written, and finish within the time limit. Both cases run
/// in one test, one after the other, so no other allocation is counted with them.
#[test]
fn the_largest_picture_is_sharpened_and_softened_within_its_bounds() {
    let (w, h) = (4096, 3072);
    assert_eq!(u64::from(w) * u64::from(h), MAX_PIXELS);
    let pixels = picture(w, h);
    let written = w as usize * h as usize * 4;
    for amount in [100_000, -100_000] {
        let c = Corrections {
            sharpness: amount,
            ..Corrections::NEUTRAL
        };
        let before = slideglance_alloc_count::bytes_alive();
        slideglance_alloc_count::reset_peak();
        let started = Instant::now();
        let out = correct_pixels(&pixels, &c).expect("corrected");
        let took = started.elapsed();
        let peak = slideglance_alloc_count::peak_bytes() - before;
        assert_eq!(out.len(), written);
        assert!(
            peak <= WORK_BUDGET + written,
            "{amount}: {peak} bytes held at most, past {} beside the {written} written",
            WORK_BUDGET
        );
        assert!(took <= TIME_LIMIT, "{amount}: {took:?}");
        eprintln!("sharpness {amount}: {peak} bytes at most, {took:?}");
    }
}

/// A picture whose sharpening rows would hold more than the budget is refused, holding next
/// to nothing while it is.
#[test]
fn a_picture_past_the_budget_is_refused_before_it_allocates() {
    // Sharpen 100 %: a radius of 12, 27 rows of 32 bytes a pixel.
    let w = u32::try_from(WORK_BUDGET / (27 * 32) + 1).expect("a width");
    let pixels = picture(w, 30);
    let c = Corrections {
        sharpness: 100_000,
        ..Corrections::NEUTRAL
    };
    let before = slideglance_alloc_count::bytes_alive();
    slideglance_alloc_count::reset_peak();
    let refused = correct_pixels(&pixels, &c);
    let peak = slideglance_alloc_count::peak_bytes() - before;
    assert!(
        matches!(refused, Err(CorrectError::Refused(Refusal::TooLarge))),
        "{refused:?}"
    );
    assert!(peak < 1 << 20, "{peak} bytes held before the refusal");
    let fits = picture(w - 1, 30);
    assert!(correct_pixels(&fits, &c).is_ok());
}
