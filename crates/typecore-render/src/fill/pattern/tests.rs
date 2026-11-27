use slideglance_draw::{Item, Paint, Pattern};

use super::*;
use crate::fill::tests::opaque;

fn spec(preset: &str, fg: &str, bg: &str) -> PatternSpec {
    PatternSpec {
        preset: preset.to_owned(),
        foreground: opaque(fg),
        background: opaque(bg),
    }
}

fn pattern(fill: &PatternSpec) -> Box<Pattern> {
    match pattern_paint(fill, None) {
        Ok(Paint::Pattern(p)) => p,
        other => panic!("a pattern, not {other:?}"),
    }
}

/// The cells of the first bitmap of the tile, as `(x, y, width, alpha)`.
fn first_bitmap(pattern: &Pattern) -> Vec<(f64, f64, f64, f64)> {
    let Some(Item::Group(first)) = pattern.items.get(1) else {
        panic!("a bitmap after the background");
    };
    first
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Path(p) => {
                let b = p.path.control_bounds();
                let alpha = match p.fill.as_ref().map(|f| &f.paint) {
                    Some(Paint::Solid(c)) => c.alpha,
                    _ => -1.0,
                };
                Some((b.x, b.y, b.width, alpha))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn pattern_known_preset_draws_its_rows_in_points() {
    let p = pattern(&spec("ltHorz", "000000", "FFFFFF"));
    // `ltHorz` is two full rows, the first and the fifth, in points.
    assert_eq!(
        first_bitmap(&p),
        [(0.0, 0.0, 8.0, 1.0), (0.0, 4.0, 8.0, 1.0)]
    );
    assert_eq!(p.transform, Affine::scale(CELL_PX, CELL_PX));
    // A background, then the bitmap nine times over.
    assert_eq!(p.items.len(), 10);
}

/// `dnDiag`, `upDiag` and `diagCross` carry a third tone in the PDF
/// PowerPoint saves: the cell to each side of a set cell, wrapping at the
/// tile's edge, at half the foreground. The other presets are two-tone.
#[test]
fn the_three_soft_presets_carry_half_tone_cells_beside_set_ones() {
    // `upDiag` row 0 sets cell 7: cells 6 and 0 are the midpoint.
    let cells = first_bitmap(&pattern(&spec("upDiag", "1F3864", "FFE699")));
    for x in [0.0, 6.0] {
        assert!(cells.contains(&(x, 0.0, 1.0, 0.5)), "{cells:?}");
    }
    let midpoints = |preset: &str| {
        first_bitmap(&pattern(&spec(preset, "1F3864", "FFE699")))
            .iter()
            .filter(|c| c.3 == 0.5)
            .count()
    };
    assert_eq!(midpoints("dnDiag"), 16);
    assert_eq!(midpoints("upDiag"), 16);
    assert_eq!(midpoints("diagCross"), 24);
    assert_eq!(midpoints("ltDnDiag"), 0);
    assert_eq!(midpoints("cross"), 0);
}

/// Every `ST_PresetPatternVal` has PowerPoint's bitmap, read from the PDF it
/// saves. A few rows checked against that reading: `dnDiag` is one cell
/// stepping down and right, `horzBrick` offsets its second course by half a
/// brick, `pct50` is a checkerboard.
#[test]
fn every_preset_has_powerpoints_bitmap() {
    const ALL: [&str; 54] = [
        "pct5",
        "pct10",
        "pct20",
        "pct25",
        "pct30",
        "pct40",
        "pct50",
        "pct60",
        "pct70",
        "pct75",
        "pct80",
        "pct90",
        "horz",
        "vert",
        "ltHorz",
        "ltVert",
        "dkHorz",
        "dkVert",
        "narHorz",
        "narVert",
        "dashHorz",
        "dashVert",
        "cross",
        "dnDiag",
        "upDiag",
        "ltDnDiag",
        "ltUpDiag",
        "dkDnDiag",
        "dkUpDiag",
        "wdDnDiag",
        "wdUpDiag",
        "dashDnDiag",
        "dashUpDiag",
        "diagCross",
        "smCheck",
        "lgCheck",
        "smGrid",
        "lgGrid",
        "dotGrid",
        "smConfetti",
        "lgConfetti",
        "horzBrick",
        "diagBrick",
        "solidDmnd",
        "openDmnd",
        "dotDmnd",
        "plaid",
        "sphere",
        "weave",
        "divot",
        "shingle",
        "wave",
        "trellis",
        "zigZag",
    ];
    for preset in ALL {
        assert!(preset_bitmap(preset).is_some(), "{preset}");
    }
    assert_eq!(
        preset_bitmap("dnDiag"),
        Some([0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01])
    );
    assert_eq!(
        preset_bitmap("horzBrick"),
        Some([0xFF, 0x80, 0x80, 0x80, 0xFF, 0x08, 0x08, 0x08])
    );
    assert_eq!(
        preset_bitmap("pct50"),
        Some([0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55])
    );
}

#[test]
fn pattern_unknown_preset_falls_back_to_solid_fg() {
    assert_eq!(
        pattern_paint(&spec("totallyUnknown", "123456", "FFFFFF"), None),
        Ok(Paint::Solid(opaque("123456")))
    );
}

/// A percentage preset is cells, not a translucent wash: `pct50` draws every
/// other cell in the foreground at full strength.
#[test]
fn a_percentage_preset_draws_cells() {
    let cells = first_bitmap(&pattern(&spec("pct50", "000000", "FFFFFF")));
    assert!(cells.iter().all(|c| c.3 == 1.0), "{cells:?}");
    assert_eq!(cells.iter().map(|c| c.2).sum::<f64>(), 32.0);
}

/// PowerPoint lays the tiles against the slide: the pattern is placed
/// through the inverse of the element's map onto the page.
#[test]
fn the_tiles_are_laid_against_the_slide() {
    let to_page = Affine::translate(100.0, 102.67);
    let Ok(Paint::Pattern(p)) = pattern_paint(&spec("pct50", "000000", "FFFFFF"), Some(to_page))
    else {
        panic!("a pattern");
    };
    assert_eq!(
        p.transform,
        quantized(Affine::translate(-100.0, -102.67).then(Affine::scale(CELL_PX, CELL_PX)))
    );
}
