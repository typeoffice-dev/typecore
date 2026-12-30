//! A run's gradient laid over its line (SlideGlance 1's `text/gradient.rs`
//! tests), against the shadings PowerPoint 16.113 for Mac wrote over a line
//! of eight 54 pt Arial Bold `M`s.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DrawError, Paint, Point, Rect, Spread};
use typecore_model::resolve::GradientStop;
use typecore_model::schema::a;
use typecore_text::applied::TextFill;
use typecore_text::drawn::DrawnLine;

use super::gradient::{gradient_over, line_box};
use crate::test_support::xml;

/// EMU per px at 96 dpi: PowerPoint wrote its shadings in EMU.
const EMU_PER_PX: f64 = 9525.0;

fn stops() -> Vec<GradientStop> {
    vec![
        GradientStop {
            position: 0.0,
            color: ResolvedColor::opaque(Rgb::new(0xFF, 0, 0)),
        },
        GradientStop {
            position: 1.0,
            color: ResolvedColor::opaque(Rgb::new(0, 0, 0xFF)),
        },
    ]
}

/// The measured line: its words 4572000 EMU from the 91440 EMU inset, its
/// box 822960 EMU tall from the 45720 EMU top inset (54 pt, Arial's 0.9724
/// ascender share).
fn measured_line() -> DrawnLine {
    let size_px = 54.0 * 96.0 / 72.0;
    DrawnLine {
        paragraph: 0,
        baseline: 45720.0 / EMU_PER_PX + size_px * 0.9724,
        words: (91440.0 / EMU_PER_PX, 4_663_440.0 / EMU_PER_PX),
        size_pt: 54.0,
        ascender_ratio: 0.9724,
        highlight_band: None,
        bullet: None,
        pieces: Vec::new(),
        trailing: Vec::new(),
        spread: 0.0,
    }
}

fn emu(p: Point) -> (f64, f64) {
    (p.x * EMU_PER_PX, p.y * EMU_PER_PX)
}

/// Within 2 EMU of what PowerPoint wrote, in whole EMU.
fn close(actual: (f64, f64), expected: (f64, f64)) -> bool {
    (actual.0 - expected.0).abs() < 20.0 && (actual.1 - expected.1).abs() < 20.0
}

/// The shadings PowerPoint wrote over the line: horizontal, 45 degrees
/// unscaled and scaled, 90 degrees; past the box the gradient repeats.
#[test]
fn a_linear_gradient_ends_where_powerpoint_ends_it() -> Result<(), DrawError> {
    for (ang, scaled, start, end) in [
        ("0", "0", (91440.0, 457_200.0), (4_663_440.0, 457_200.0)),
        (
            "2700000",
            "0",
            (1_028_700.0, -891_540.0),
            (3_726_180.0, 1_805_940.0),
        ),
        (
            "2700000",
            "1",
            (2_233_956.0, -339_932.9),
            (2_520_924.0, 1_254_333.0),
        ),
        (
            "5400000",
            "0",
            (2_377_440.0, 45720.0),
            (2_377_440.0, 868_680.0),
        ),
    ] {
        let fill: a::GradientFillProperties = xml(&format!(
            r#"<a:gradFill><a:lin ang="{ang}" scaled="{scaled}"/></a:gradFill>"#
        ));
        let text = TextFill::Gradient {
            stops: stops(),
            fill: &fill,
        };
        let Some(Paint::Linear(g)) = gradient_over(&text, line_box(&measured_line()))? else {
            panic!("a linear gradient");
        };
        assert!(
            close(emu(g.start), start) && close(emu(g.end), end),
            "{ang} {scaled}: {:?} {:?}",
            emu(g.start),
            emu(g.end)
        );
        assert_eq!(g.spread, Spread::Repeat);
    }
    let flipped: a::GradientFillProperties =
        xml(r#"<a:gradFill flip="x"><a:lin ang="0"/></a:gradFill>"#);
    let text = TextFill::Gradient {
        stops: stops(),
        fill: &flipped,
    };
    let Some(Paint::Linear(g)) = gradient_over(&text, line_box(&measured_line()))? else {
        panic!("a linear gradient");
    };
    assert_eq!(g.spread, Spread::Reflect, "a flip mirrors every other copy");
    Ok(())
}

/// The box stands 1.2 of the size tall about the baseline, the ascender
/// share above it: 54 pt Arial on a baseline 56.6 pt down puts the top
/// 52.51 pt above it, where PowerPoint's shading started 52.50 to 52.62 pt
/// above.
#[test]
fn the_box_stands_its_ascender_share_above_the_baseline() {
    let px = |pt: f64| pt * 96.0 / 72.0;
    let mut line = measured_line();
    line.baseline = px(56.6);
    line.words = (px(7.2), px(367.2));
    let b = line_box(&line);
    assert!((b.height * 0.75 - 64.8).abs() < 1e-9);
    assert!((56.6 - b.y * 0.75 - 52.51).abs() < 0.01);
    assert!((b.width * 0.75 - 360.0).abs() < 1e-9);
}

/// A path gradient centres on the box and ends on the circle through its
/// corners: PowerPoint's radial shading over the measured line had its
/// centre at (2377440, 457200) and its end radius 2322738 EMU.
#[test]
fn a_path_gradient_ends_on_the_circle_through_the_corners() -> Result<(), DrawError> {
    let fill: a::GradientFillProperties = xml(
        r#"<a:gradFill><a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path></a:gradFill>"#,
    );
    let text = TextFill::Gradient {
        stops: stops(),
        fill: &fill,
    };
    let Some(Paint::Radial(g)) = gradient_over(&text, line_box(&measured_line()))? else {
        panic!("a radial gradient");
    };
    assert!(close(emu(g.center()), (2_377_440.0, 457_200.0)));
    assert!((g.radius() * EMU_PER_PX - 2_322_738.0).abs() < 100.0);
    Ok(())
}

/// A gradient with no stops paints nothing of its own.
#[test]
fn a_gradient_with_no_stops_paints_no_gradient() -> Result<(), DrawError> {
    let fill: a::GradientFillProperties = xml(r#"<a:gradFill><a:lin ang="0"/></a:gradFill>"#);
    let text = TextFill::Gradient {
        stops: Vec::new(),
        fill: &fill,
    };
    assert_eq!(gradient_over(&text, line_box(&measured_line()))?, None);
    Ok(())
}

/// A path that leaves a part of the line's box: PowerPoint 16.114 drew a circle in letters from the circle
/// round that part to the one round the box, and a rectangular path as four bands about it
/// (`testing/powerpoint-probes/overlay-blends`, `letter-runs`).
#[test]
fn a_path_gradient_in_letters_starts_from_the_part_its_insets_leave() -> Result<(), DrawError> {
    let paint = |path: &str, insets: &str| {
        let fill: a::GradientFillProperties = xml(&format!(
            r#"<a:gradFill><a:path path="{path}"><a:fillToRect {insets}/></a:path></a:gradFill>"#
        ));
        let text = TextFill::Gradient {
            stops: stops(),
            fill: &fill,
        };
        gradient_over(&text, Rect::new(20.0, 330.0, 853.0, 153.6))
    };
    let part = r#"l="20000" t="20000" r="60000" b="60000""#;
    let Some(Paint::Radial(g)) = paint("circle", part)? else {
        panic!("a radial gradient");
    };
    let got = [g.focus().x, g.focus().y, g.focus_radius(), g.radius()];
    for (got, want) in got.into_iter().zip([275.9, 376.08, 86.672, 433.36]) {
        assert!((got - want).abs() < 0.001, "{got} for {want}");
    }
    let whole = paint("circle", r#"l="0""#)?;
    assert!(matches!(whole, Some(Paint::Solid(_))), "{whole:?}");
    for path in ["rect", "shape"] {
        let Some(Paint::Pattern(p)) = paint(path, part)? else {
            panic!("a pattern");
        };
        assert_eq!(p.items.len(), 5);
    }
    Ok(())
}
