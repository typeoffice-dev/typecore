//! Shadings painted through a clip path, the shape PowerPoint's Quartz
//! export gives gradient-filled text: glyph outlines clipped (`W* n`) and
//! filled by `sh`, with no text operator on the page.

use slideglance_pdf_inspect::{ShadedClip, read_glyphs};

// The glyph assertions in `common` are for the cases that read text.
#[allow(dead_code)]
mod common;

use common::{EPSILON, file, stream};

fn page(content: &[u8]) -> Vec<u8> {
    file(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (
            2,
            b"<< /Type /Pages /MediaBox [0 0 720 540] /Count 1 /Kids [3 0 R] >>".to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>".to_vec(),
        ),
        (5, stream("", content)),
    ])
}

fn assert_region(read: &ShadedClip, want: [f64; 4]) {
    let got = [read.left, read.top, read.right, read.bottom];
    assert!(
        got.iter().zip(want).all(|(a, b)| (a - b).abs() < EPSILON),
        "region {got:?}, expected {want:?}"
    );
}

#[test]
fn a_shading_through_glyph_outlines_records_the_clip_bounds() {
    // Two outlines (a triangle and a curve) under a translation, clipped
    // with W* n and shaded: the bounds are the union of both subpaths in
    // device space. Then a shading with no clip, and one whose clip was
    // restored away by Q, record nothing.
    let content = b"q 1 0 0 1 10 20 cm \
        100 400 m 130 400 l 115 430 l h \
        140 400 m 150 380 160 440 170 400 c h W* n /Sh1 sh Q \
        /Sh2 sh \
        q 0 0 50 50 re W n Q /Sh3 sh";
    let pages = read_glyphs(&page(content)).expect("the fixture reads");
    let clips = &pages[0].shaded_clips;
    assert_eq!(clips.len(), 1, "{clips:?}");
    // Device bounds x 110..180, y 400..460 (the curve's control points
    // count); y down at 96 dpi from the 540 pt top.
    assert_region(
        &clips[0],
        [
            110.0 * 4.0 / 3.0,
            (540.0 - 460.0) * 4.0 / 3.0,
            180.0 * 4.0 / 3.0,
            (540.0 - 400.0) * 4.0 / 3.0,
        ],
    );
    assert!(clips[0].contains(150.0 * 4.0 / 3.0, 100.0 * 4.0 / 3.0 + 10.0));
    assert!(!clips[0].contains(100.0, 100.0));
    assert_eq!(pages[0].glyphs.len(), 0);
}

#[test]
fn nested_clips_narrow_and_a_fill_without_w_does_not_clip() {
    // A filled rectangle sets no clip; the page-wide clip, then a
    // smaller one inside it, leave the intersection in force.
    let content = b"0 0 720 540 re f \
        0 0 720 540 re W n 100 100 200 200 re W n 50 150 100 100 re W n /Sh1 sh";
    let pages = read_glyphs(&page(content)).expect("the fixture reads");
    let clips = &pages[0].shaded_clips;
    assert_eq!(clips.len(), 1, "{clips:?}");
    // x 100..150, y 150..250 in points.
    assert_region(
        &clips[0],
        [
            100.0 * 4.0 / 3.0,
            (540.0 - 250.0) * 4.0 / 3.0,
            150.0 * 4.0 / 3.0,
            (540.0 - 150.0) * 4.0 / 3.0,
        ],
    );
}
