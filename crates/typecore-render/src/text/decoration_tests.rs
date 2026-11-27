//! A run's underline and strikethrough (SlideGlance 1's `text/decoration.rs`
//! tests): one rectangle per line, dashes or a wave for a patterned
//! underline, the underline's own colour and stroke, lines that meet drawn
//! as one band, and every line on the text block's point grid.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{DrawError, Item, Paint};
use slideglance_font::decoration::DecorationMetrics;
use slideglance_font::text_model::{RunProperties, StrikeType, TextOutline, UnderlineType};
use slideglance_units::Emu;

use super::decoration::{
    DecorationRect, LinePaints, decoration_items, decoration_rects, snap_to_point_grid,
};

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

fn text_colour() -> ResolvedColor {
    ResolvedColor::opaque(Rgb::new(0x11, 0x22, 0x33))
}

fn paints(underline: Option<ResolvedColor>) -> LinePaints {
    LinePaints {
        text: Paint::Solid(text_colour()),
        underline,
    }
}

fn run(underline: Option<UnderlineType>, strike: Option<StrikeType>) -> RunProperties {
    RunProperties {
        underline,
        strike,
        ..RunProperties::default()
    }
}

fn rects(props: &RunProperties, width: f64, size_px: f64) -> Vec<DecorationRect> {
    decoration_rects(
        (10.0, 100.0, width),
        size_px,
        props,
        &DecorationMetrics::FALLBACK,
        &paints(None),
    )
}

#[test]
fn a_double_kind_draws_two_rectangles_and_a_single_one_draws_one() -> Result<(), DrawError> {
    for (underline, strike, count) in [
        (Some(UnderlineType::Single), None, 1),
        (Some(UnderlineType::Double), None, 2),
        (Some(UnderlineType::WavyDouble), None, 2),
        (None, Some(StrikeType::Single), 1),
        (None, Some(StrikeType::Double), 2),
        (Some(UnderlineType::Double), Some(StrikeType::Double), 4),
        (Some(UnderlineType::None), Some(StrikeType::None), 0),
    ] {
        let drawn = rects(&run(underline, strike), 50.0, 128.0);
        assert_eq!(drawn.len(), count, "{underline:?} {strike:?}");
        let items = decoration_items(drawn)?;
        assert_eq!(items.len(), count);
        for item in &items {
            let Item::Path(path) = item else {
                panic!("a filled path");
            };
            assert_eq!(
                path.fill.as_ref().map(|f| &f.paint),
                Some(&Paint::Solid(text_colour()))
            );
        }
    }
    Ok(())
}

/// A dashed underline draws its dashes as rectangles along the run and a
/// wave draws one filled outline in the run's place (Calibri figures at
/// 48 pt, t 3 pt: dots 4 px every 8 px along a 64 px run).
#[test]
fn a_patterned_underline_draws_dashes_or_a_wave() {
    let dotted = rects(&run(Some(UnderlineType::Dotted), None), 64.0, 64.0);
    assert_eq!(dotted.len(), 8, "{:?}", dotted.len());
    assert!((dotted[1].x - 18.0).abs() < 1e-9 && (dotted[1].w - 4.0).abs() < 1e-9);
    let wave = rects(&run(Some(UnderlineType::Wavy), None), 64.0, 64.0);
    assert_eq!(wave.len(), 1);
    assert!((wave[0].x - 10.0).abs() < 1e-9);
    assert!(wave[0].outline.is_some(), "a wave is an outline");
}

#[test]
fn an_underline_takes_its_own_colour_and_a_run_of_no_width_draws_nothing() {
    let red = ResolvedColor::opaque(Rgb::new(0xC0, 0, 0));
    let props = run(Some(UnderlineType::Single), Some(StrikeType::Single));
    let m = DecorationMetrics::FALLBACK;
    let drawn = decoration_rects((0.0, 0.0, 40.0), 20.0, &props, &m, &paints(Some(red)));
    assert_eq!(drawn[0].paint, Paint::Solid(red));
    assert_eq!(drawn[1].paint, Paint::Solid(text_colour()));
    assert!(decoration_rects((0.0, 0.0, 0.0), 20.0, &props, &m, &paints(Some(red))).is_empty());
}

fn at(grid_top: f64, down_pt: f64) -> DecorationRect {
    DecorationRect {
        x: 0.0,
        y: grid_top + down_pt * PX_PER_PT,
        w: 10.0,
        h: PX_PER_PT,
        paint: Paint::Solid(text_colour()),
        outline: None,
    }
}

/// Each line's top moves to the nearest whole point below the text area's
/// top, which is not the rectangles' origin: PowerPoint drew Calibri single
/// underlines whose face put them 18.92, 57.08 and 12.38 pt below the text
/// area's top at 19, 57 and 12.
#[test]
fn a_line_lies_a_whole_number_of_points_below_the_text_area() {
    let grid_top = 3.6 * PX_PER_PT;
    let mut drawn = vec![
        at(grid_top, 18.92),
        at(grid_top, 57.08),
        at(grid_top, 12.38),
    ];
    snap_to_point_grid(&mut drawn, grid_top);
    for (r, expected) in drawn.iter().zip([19.0, 57.0, 12.0]) {
        let below = (r.y - grid_top) / PX_PER_PT;
        assert!(
            (below - expected).abs() < 1e-9,
            "{below} against {expected}"
        );
        assert!((r.h - PX_PER_PT).abs() < 1e-12, "the thickness stays");
    }
}

/// A line halfway between two points goes to the upper one, a tie a hair
/// off the half is still a tie, and a line clear of the half goes to the
/// nearer point (Calibri's strikethrough 2.5, 3.5, 4.5 and 13.5 pt above
/// whole-point baselines, drawn 3, 4, 5 and 14 pt above them).
#[test]
fn a_line_halfway_between_two_points_goes_to_the_upper_one() {
    let grid_top = 3.6 * PX_PER_PT;
    let mut drawn = vec![
        at(grid_top, 9.0 - 2.5),
        at(grid_top, 13.0 - 3.5),
        at(grid_top, 17.0 - 4.5 + 1e-9),
        at(grid_top, 51.0 - 13.5 - 1e-9),
        at(grid_top, 20.0 - 2.4),
        at(grid_top, 20.0 - 2.6),
    ];
    snap_to_point_grid(&mut drawn, grid_top);
    for (r, expected) in drawn.iter().zip([6.0, 9.0, 12.0, 37.0, 18.0, 17.0]) {
        let below = (r.y - grid_top) / PX_PER_PT;
        assert!(
            (below - expected).abs() < 1e-9,
            "{below} against {expected}"
        );
    }
}

/// A double underline whose two lines meet is one rectangle (Calibri
/// figures at 18 pt, t 1: one rectangle two points tall); at 48 pt the
/// lines stand apart and stay two; a dotted line's pieces sit side by side
/// and are never joined.
#[test]
fn lines_that_meet_draw_as_one_band() {
    let double = run(Some(UnderlineType::Double), None);
    let small = rects(&double, 40.0, 18.0 * PX_PER_PT);
    assert_eq!(small.len(), 1);
    assert!(
        (small[0].h - 2.0 * PX_PER_PT).abs() < 1e-9,
        "{}",
        small[0].h
    );
    assert_eq!(rects(&double, 40.0, 48.0 * PX_PER_PT).len(), 2);
    let dotted = run(Some(UnderlineType::Dotted), None);
    assert_eq!(rects(&dotted, 40.0, 18.0 * PX_PER_PT).len(), 15);
}

/// An underline's own stroke (`a:uLn`) sets its thickness: 25400 EMU is two
/// points, drawn as two whole points.
#[test]
fn an_underline_line_of_its_own_sets_colour_and_thickness() {
    let blue = ResolvedColor::opaque(Rgb::new(0, 0, 0xFF));
    let props = RunProperties {
        underline_line: Some(TextOutline {
            width: Emu::new(25_400),
        }),
        ..run(Some(UnderlineType::Single), None)
    };
    let drawn = decoration_rects(
        (0.0, 0.0, 40.0),
        20.0,
        &props,
        &DecorationMetrics::FALLBACK,
        &paints(Some(blue)),
    );
    assert_eq!(drawn.len(), 1);
    assert!(
        (drawn[0].h - 2.0 * PX_PER_PT).abs() < 1e-9,
        "{}",
        drawn[0].h
    );
    assert_eq!(drawn[0].paint, Paint::Solid(blue));
}
