//! The step PowerPoint's shrink takes, against the settings it was measured to write.

use super::{AutofitRanges, NormalFit, POWERPOINT_RANGES, step};

fn fit(font_scale: i32, ln_spc_reduction: i32) -> NormalFit {
    NormalFit {
        font_scale,
        ln_spc_reduction,
    }
}

/// Every setting a shrink visits from full size, in order.
fn shrink_order(ranges: AutofitRanges) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let mut at = NormalFit::FULL;
    loop {
        out.push((at.font_scale, at.ln_spc_reduction));
        let next = step(ranges, true, at);
        if next == at {
            return out;
        }
        at = next;
    }
}

/// From full size the shrink takes a line step, then a font step that gives the line
/// step back, and alternates until the line spacing holds its largest reduction; then
/// only the font shrinks, to the floor. PowerPoint 16.114 wrote every one of these but
/// (92.5, 0), which is taller than (100, 10) at whole points and so never the first to
/// fit (`testing/powerpoint-probes/autofit`, `readings.tsv`).
#[test]
fn the_shrink_visits_powerpoints_settings_in_order() {
    let mut expected = vec![
        (100_000, 0),
        (100_000, 10_000),
        (92_500, 0),
        (92_500, 10_000),
        (92_500, 20_000),
        (85_000, 10_000),
        (85_000, 20_000),
    ];
    let mut f = 77_500;
    while f >= 25_000 {
        expected.push((f, 20_000));
        f -= 7_500;
    }
    assert_eq!(shrink_order(POWERPOINT_RANGES), expected);
}

/// Growing retraces the shrink step for step, so a climb from any stated setting reaches
/// the setting a shrink from full size would.
#[test]
fn growing_undoes_each_shrink_step() {
    let order = shrink_order(POWERPOINT_RANGES);
    for pair in order.windows(2) {
        let (big, small) = (fit(pair[0].0, pair[0].1), fit(pair[1].0, pair[1].1));
        assert_eq!(step(POWERPOINT_RANGES, false, small), big, "{small:?}");
    }
    assert_eq!(
        step(POWERPOINT_RANGES, false, NormalFit::FULL),
        NormalFit::FULL
    );
}
