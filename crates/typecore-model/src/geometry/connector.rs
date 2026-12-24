//! The route of an elbow or a curved connector between its two ends, connection sites it is
//! glued to or points: how many runs it has (the number its preset's name ends in, `bentConnector2` to
//! `bentConnector5`), where it turns and the box it is written in.
//!
//! PowerPoint 16.114 routes such a connector anew whenever a shape at either end moves and
//! keeps no adjust value of its author's (measured over 2016 connectors: every pair of sides
//! of two rectangles with the second at 49 places round the first, thicker lines and arrow
//! heads, curved connectors, and turned, flipped and other shapes). The rule, with the page
//! turned so that the start faces right:
//!
//! - the connector leaves a shape by 0.25 in before it turns, and passes a shape it goes round
//!   by as much;
//! - a run that crosses a gap between the two shapes stands in the middle of the gap;
//! - the way a site faces is its angle in the preset's definition, flipped and turned with its
//!   shape, to the nearest quarter turn;
//! - the boxes gone round are the shapes' own, before their turn: a turned shape is gone round
//!   as if it stood upright.
//!
//! An end glued to nothing is a point that faces the other end along the longer side of the box
//! between the two, as PowerPoint 16.114 draws a connector to an empty place, or one whose end
//! is dragged there: a box taller than wide is entered upright, a wider one level.

use super::eval::ConnectionSite;

/// How far a connector runs out of a shape before it turns, and how far it stands off a shape
/// it goes round, in EMU: a quarter of an inch.
const CLEARANCE: f64 = 228_600.0;

/// The side a box takes in place of none where a turn is stated as a part of it, in EMU: one
/// point.
const LEAST_SIDE: f64 = 12_700.0;

/// A quarter turn and a full one in 60,000ths of a degree.
const QUARTER: f64 = 5_400_000.0;
const FULL: f64 = 21_600_000.0;

/// A box on the page, in EMU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectorArea {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// An end of a connector: glued to a connection site of a shape, or free ([`GluedEnd::free`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GluedEnd {
    /// Where it stands on the page, and the way it faces there: in 60,000ths of a degree
    /// clockwise from the right, the shape's flips and turn counted.
    pub site: ConnectionSite,
    /// The shape's box before its own turn.
    pub area: ConnectorArea,
}

impl GluedEnd {
    /// The end at the point `at` of a connector whose other end is at `other`, glued to nothing.
    #[must_use]
    pub fn free(at: (f64, f64), other: (f64, f64)) -> Self {
        let (dx, dy) = (other.0 - at.0, other.1 - at.1);
        let quarters = match (dy.abs() > dx.abs(), dx < 0.0, dy < 0.0) {
            (false, false, _) => 0.0,
            (true, _, false) => 1.0,
            (false, true, _) => 2.0,
            (true, _, true) => 3.0,
        };
        GluedEnd {
            site: ConnectionSite {
                x: at.0,
                y: at.1,
                angle: quarters * QUARTER,
            },
            area: ConnectorArea {
                left: at.0,
                top: at.1,
                right: at.0,
                bottom: at.1,
            },
        }
    }
}

/// The box a connector is written in: its path runs from the box's own top left corner to its
/// bottom right one, mirrored by the flips and then turned about the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectorFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// In 60,000ths of a degree clockwise: whole quarter turns.
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// How a connector routed from one end to the other is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectorRoute {
    /// The straight runs of an elbow from end to end, 2 to 5: the number its preset's name ends
    /// in.
    pub runs: usize,
    /// `adj1` and on, one for each turn a preset of that many runs places, in 100,000ths of the
    /// box's width (`adj1`, `adj3`) and height (`adj2`).
    pub adjust: Vec<i64>,
    pub frame: ConnectorFrame,
}

/// The family of presets a connector drawn with `preset` is routed within, its name without the
/// count of its runs (`bentConnector` or `curvedConnector`), and that count, 2 to 5. `None` for a
/// preset that is drawn from end to end.
#[must_use]
pub fn routed_family(preset: &str) -> Option<(&str, usize)> {
    let family = preset.strip_suffix(['2', '3', '4', '5'])?;
    let runs = preset[family.len()..].parse().ok()?;
    matches!(family, "bentConnector" | "curvedConnector").then_some((family, runs))
}

/// The box of a straight connector from `start` to `end`.
#[must_use]
pub fn connector_span(start: (f64, f64), end: (f64, f64)) -> ConnectorFrame {
    framed(start, end, 0)
}

/// The box of a connector of `runs` runs from `start` to `end`: its first run leaves `start` the
/// way that end faces, and the turns stand where its adjust values say.
#[must_use]
pub fn connector_leaving(
    start: &ConnectionSite,
    end: &ConnectionSite,
    runs: usize,
) -> ConnectorFrame {
    let way = facing(start.angle);
    let mut frame = framed(whole(*start), whole(*end), way);
    let turns = runs.saturating_sub(2);
    // A turn is stated as a part of the box's side: a box without that side takes a point.
    if turns > 0 && frame.width == 0.0 {
        frame.width = LEAST_SIDE;
    }
    // Two level sites that face each other are joined by a straight line. PowerPoint gives its
    // box a point as well, which draws a step in the middle of the line; it is left out here.
    let straight = turns == 1 && (facing(end.angle) + 4 - way) % 4 == 2;
    if turns > 0 && frame.height == 0.0 && !straight {
        frame.height = LEAST_SIDE;
    }
    frame
}

/// The route from `start` to `end`.
#[must_use]
pub fn connector_route(start: &GluedEnd, end: &GluedEnd) -> ConnectorRoute {
    let way = facing(start.site.angle);
    let back = (4 - way) % 4;
    let from = turned(whole(start.site), back);
    let to = turned(whole(end.site), back);
    let arrives = (facing(end.site.angle) + back) % 4;
    let turns = turns(
        from,
        turned_area(start.area, back),
        to,
        turned_area(end.area, back),
        arrives,
    );
    let runs = turns.len() + 2;
    let frame = connector_leaving(&start.site, &end.site, runs);
    // The sides the turns are parts of, each the way the connector goes: a side that the box
    // takes in place of none goes on from the start.
    let side = |apart: f64, own: f64| if apart == 0.0 { own } else { apart };
    let across = side(to.0 - from.0, frame.width);
    let down = side(to.1 - from.1, frame.height);
    let adjust = turns
        .iter()
        .enumerate()
        .map(|(i, at)| {
            let part = match i % 2 {
                0 => (at - from.0) / across,
                _ => (at - from.1) / down,
            };
            (part * 100_000.0).round_ties_even() as i64
        })
        .collect();
    ConnectorRoute {
        runs,
        adjust,
        frame,
    }
}

/// The sites, one of each list, with the least straight distance between them, the first pair of
/// equal ones: where PowerPoint puts the ends of a connector it is told to reroute (measured over
/// 67 pairs of shapes). `None` when either list is empty.
#[must_use]
pub fn nearest_sites(from: &[ConnectionSite], to: &[ConnectionSite]) -> Option<(usize, usize)> {
    let mut best: Option<((usize, usize), f64)> = None;
    for (i, a) in from.iter().enumerate() {
        for (j, b) in to.iter().enumerate() {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let apart = dx * dx + dy * dy;
            // Under one EMU nearer is the noise of a turned shape's sites.
            if best.is_none_or(|(_, least)| apart < least - 1.0) {
                best = Some(((i, j), apart));
            }
        }
    }
    best.map(|(pair, _)| pair)
}

/// A site's place in whole EMU, the unit a box is written in.
fn whole(site: ConnectionSite) -> (f64, f64) {
    (site.x.round_ties_even(), site.y.round_ties_even())
}

/// The quarter turns from the right to the way `angle` faces, clockwise: right 0, down 1,
/// left 2, up 3.
fn facing(angle: f64) -> u8 {
    match (angle.rem_euclid(FULL) / QUARTER + 0.5).floor() as i64 {
        1 => 1,
        2 => 2,
        3 => 3,
        _ => 0,
    }
}

/// `p` turned clockwise about the origin by `quarters` quarter turns.
fn turned((x, y): (f64, f64), quarters: u8) -> (f64, f64) {
    match quarters % 4 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
}

fn turned_area(a: ConnectorArea, quarters: u8) -> ConnectorArea {
    let (x0, y0) = turned((a.left, a.top), quarters);
    let (x1, y1) = turned((a.right, a.bottom), quarters);
    ConnectorArea {
        left: x0.min(x1),
        top: y0.min(y1),
        right: x0.max(x1),
        bottom: y0.max(y1),
    }
}

/// `a` with top and bottom changed over.
fn mirrored_area(a: ConnectorArea) -> ConnectorArea {
    ConnectorArea {
        top: -a.bottom,
        bottom: -a.top,
        ..a
    }
}

/// Where the path from `start`, which faces right, to `end`, which faces `way`, turns: the x
/// of its first run's end, the y of the second's, the x of the third's. The last turn is the
/// end's own x or y and is not listed.
fn turns(
    start: (f64, f64),
    a: ConnectorArea,
    end: (f64, f64),
    b: ConnectorArea,
    way: u8,
) -> Vec<f64> {
    match way {
        0 => same_way(start, a, end, b),
        2 => facing_each_other(start, a, end, b),
        // The end faces down: the mirror image of one that faces up, whose first corner is
        // turned clockwise.
        1 => across(
            (start.0, -start.1),
            mirrored_area(a),
            (end.0, -end.1),
            mirrored_area(b),
            true,
        )
        .into_iter()
        .enumerate()
        .map(|(i, at)| if i % 2 == 1 { -at } else { at })
        .collect(),
        _ => across(start, a, end, b, false),
    }
}

fn middle(a: f64, b: f64) -> f64 {
    (a + b) / 2.0
}

/// The end faces left, towards a start before it.
fn facing_each_other(
    (x0, y0): (f64, f64),
    a: ConnectorArea,
    (x1, y1): (f64, f64),
    b: ConnectorArea,
) -> Vec<f64> {
    if x1 > x0 {
        return vec![middle(x0, x1)];
    }
    let run = if b.bottom < a.top {
        middle(b.bottom, a.top)
    } else if b.top > a.bottom {
        middle(a.bottom, b.top)
    } else if y0 <= y1 {
        a.bottom.max(b.bottom) + CLEARANCE
    } else {
        a.top.min(b.top) - CLEARANCE
    };
    vec![x0 + CLEARANCE, run, x1 - CLEARANCE]
}

/// The end faces right, as the start does.
fn same_way(
    (x0, y0): (f64, f64),
    a: ConnectorArea,
    (x1, y1): (f64, f64),
    b: ConnectorArea,
) -> Vec<f64> {
    // How far from the site `y` of `shape` the way round it runs: far enough to clear the shape
    // on either side.
    let away = |y: f64, shape: ConnectorArea| (y - shape.top).max(shape.bottom - y) + CLEARANCE;
    if b.right < a.left && y1 > a.top && y1 < a.bottom {
        // Round the start's shape and in through the gap.
        let away = away(y0, a);
        let run = if y0 == y1 { y0 - away } else { y0 + away };
        return vec![
            x0 + CLEARANCE,
            run,
            x0 - (a.right - middle(a.left, b.right)),
        ];
    }
    if b.left > a.right && y0 > b.top && y0 < b.bottom {
        // Through the gap and round the end's shape.
        let away = away(y1, b);
        let run = if y0 == y1 { y1 + away } else { y1 - away };
        return vec![x0 + (b.left - a.right) / 2.0, run, x1 + CLEARANCE];
    }
    vec![a.right.max(b.right) + CLEARANCE]
}

/// The end faces up; `clockwise` where the page is mirrored and it faces down.
fn across(
    (x0, y0): (f64, f64),
    a: ConnectorArea,
    (x1, y1): (f64, f64),
    b: ConnectorArea,
    clockwise: bool,
) -> Vec<f64> {
    if x1 > x0 && y1 > y0 {
        return Vec::new();
    }
    // A run in the gap between the two shapes clears both, which leaves the other run one
    // shape to clear.
    let (beside, below) = (b.left > a.right, b.top > a.bottom);
    let first = if beside {
        x0 + (b.left - a.right) / 2.0
    } else if below {
        x0 + CLEARANCE
    } else {
        a.right.max(b.right) + CLEARANCE
    };
    let second = if below {
        middle(a.bottom, b.top)
    } else if beside && clockwise {
        b.top - CLEARANCE
    } else {
        a.top.min(b.top) - CLEARANCE
    };
    vec![first, second]
}

/// The box whose path leaves `start` for `end`, turned by `way` quarter turns.
fn framed(start: (f64, f64), end: (f64, f64), way: u8) -> ConnectorFrame {
    let back = (4 - way) % 4;
    let (x0, y0) = turned(start, back);
    let (x1, y1) = turned(end, back);
    let (width, height) = ((x1 - x0).abs(), (y1 - y0).abs());
    let (cx, cy) = (middle(start.0, end.0), middle(start.1, end.1));
    // Half a turn is both flips, so each box has two spellings; these are PowerPoint's.
    let (way, flip_h, flip_v) = match (way, x1 < x0, y1 < y0) {
        (1, false, true) => (3, true, false),
        (3, false, false) => (1, true, true),
        own => own,
    };
    ConnectorFrame {
        x: cx - width / 2.0,
        y: cy - height / 2.0,
        width,
        height,
        rotation: f64::from(way) * QUARTER,
        flip_h,
        flip_v,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::preset;
    use super::*;

    /// The rectangle every connector of [`MEASURED`] starts at, 1.5 by 1 in.
    const START: ConnectorArea = ConnectorArea {
        left: 3_886_200.0,
        top: 2_971_800.0,
        right: 5_257_800.0,
        bottom: 3_886_200.0,
    };
    /// The size of the rectangle it ends at, 0.6 by 0.4 in.
    const END: (f64, f64) = (548_640.0, 365_760.0);

    /// A connector PowerPoint 16.114 routed: the sites it joins (a rectangle's: top 0, left 1,
    /// bottom 2, right 3), where the rectangle it ends at stands, and what was written: the runs
    /// its preset names, its adjust values, its box, its turn in degrees and its flips.
    type Measured = (
        (usize, usize),
        (i64, i64),
        usize,
        &'static [i64],
        [i64; 4],
        (u16, &'static str),
    );

    #[rustfmt::skip]
    const MEASURED: &[Measured] = &[
        // The end faces the start and lies ahead, or the connector goes round to it: through a
        // gap above or below the start's shape, else past both shapes.
        ((2, 0), (640_080, 4_480_560), 3, &[50_000], [2_446_020, 2_354_580, 594_360, 3_657_600], (90, "")),
        ((0, 2), (640_080, 548_640), 3, &[50_000], [1_714_500, 114_300, 2_057_400, 3_657_600], (270, "V")),
        ((0, 2), (640_080, 3_246_120), 5, &[-35_714, 55_625, 135_714], [2_423_160, 1_463_040, 640_080, 3_657_600], (270, "HV")),
        ((3, 1), (640_080, 4_480_560), 5, &[-4_950, 61_111, 104_950], [640_080, 3_429_000, 4_617_720, 1_234_440], (0, "H")),
        ((2, 0), (3_474_720, 548_640), 5, &[-6_849, 161_111, 106_849], [2_491_740, 1_805_940, 3_337_560, 822_960], (90, "H")),
        ((1, 3), (3_474_720, 3_246_120), 5, &[-166_667, 5_400_000, 266_667], [3_886_200, 3_429_000, 137_160, 12_700], (180, "H")),
        ((0, 2), (3_474_720, 3_246_120), 5, &[-35_714, 161_111, 135_714], [3_840_480, 2_880_360, 640_080, 822_960], (270, "HV")),
        // The end faces the way the start does: past both shapes, or round the one that lies
        // before the other's site.
        ((1, 1), (4_297_680, 548_640), 3, &[-55_556], [3_886_200, 731_520, 411_480, 2_697_480], (180, "H")),
        ((0, 0), (640_080, 548_640), 3, &[109_434], [1_531_620, -68_580, 2_423_160, 3_657_600], (270, "V")),
        ((3, 3), (5_394_960, 3_246_120), 5, &[10_000, 3_240_000, 133_333], [5_257_800, 3_429_000, 685_800, 12_700], (0, "")),
        ((2, 2), (4_297_680, 548_640), 5, &[-7_692, -7_200_000, 65_385], [3_086_100, 2_400_300, 2_971_800, 12_700], (90, "H")),
        // The end faces across, a quarter turn back from the start's way.
        ((1, 2), (640_080, 548_640), 2, &[], [914_400, 914_400, 2_971_800, 2_514_600], (180, "")),
        ((3, 0), (5_394_960, 3_246_120), 4, &[16_667, 375_000], [5_257_800, 3_246_120, 411_480, 182_880], (0, "V")),
        ((2, 3), (5_120_640, 4_480_560), 4, &[38_235, 120_833], [4_732_020, 3_726_180, 777_240, 1_097_280], (270, "H")),
        ((0, 1), (5_394_960, 3_246_120), 4, &[-50_000, 91_667], [4_754_880, 2_788_920, 457_200, 822_960], (270, "H")),
        ((3, 0), (640_080, 3_246_120), 4, &[-5_263, 375_000], [914_400, 3_246_120, 4_343_400, 182_880], (0, "HV")),
        ((2, 3), (5_120_640, 548_640), 4, &[-7_246, 120_833], [3_543_300, 1_760_220, 3_154_680, 1_097_280], (90, "HV")),
        ((1, 2), (3_474_720, 3_246_120), 4, &[466_667, 375_000], [3_749_040, 3_429_000, 137_160, 182_880], (180, "V")),
        ((3, 0), (5_120_640, 548_640), 4, &[466_667, 107_937], [5_257_800, 548_640, 137_160, 2_880_360], (0, "V")),
        // The end faces across, a quarter turn on.
        ((1, 0), (640_080, 3_840_480), 2, &[], [914_400, 3_429_000, 2_971_800, 411_480], (180, "V")),
        ((0, 3), (4_297_680, 548_640), 4, &[45_918, 183_333], [3_589_020, 1_714_500, 2_240_280, 274_320], (90, "HV")),
        ((2, 1), (640_080, 4_480_560), 4, &[38_235, 105_814], [2_217_420, 2_308_860, 777_240, 3_931_920], (90, "")),
        ((0, 3), (640_080, 3_246_120), 4, &[-50_000, 60_135], [2_651_760, 1_508_760, 457_200, 3_383_280], (270, "HV")),
        ((3, 2), (640_080, 3_246_120), 4, &[-5_263, 375_000], [914_400, 3_429_000, 4_343_400, 182_880], (0, "H")),
        ((2, 1), (640_080, 548_640), 4, &[-7_246, 105_814], [1_028_700, 342_900, 3_154_680, 3_931_920], (90, "H")),
        ((1, 0), (3_474_720, 3_246_120), 4, &[466_667, 375_000], [3_749_040, 3_246_120, 137_160, 182_880], (180, "")),
        ((3, 2), (5_120_640, 3_840_480), 4, &[466_667, 129_412], [5_257_800, 3_429_000, 137_160, 777_240], (0, "")),
    ];

    /// The rectangle of `width` by `height` at `left`, `top`.
    fn area(left: f64, top: f64, (width, height): (f64, f64)) -> ConnectorArea {
        ConnectorArea {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    /// Every connection site of the rectangle `area`, on the page.
    fn sites(area: ConnectorArea) -> Vec<ConnectionSite> {
        preset("rect")
            .unwrap()
            .connection_sites(
                area.right - area.left,
                area.bottom - area.top,
                &BTreeMap::new(),
            )
            .into_iter()
            .map(|s| ConnectionSite {
                x: area.left + s.x,
                y: area.top + s.y,
                ..s
            })
            .collect()
    }

    fn glued(area: ConnectorArea, site: usize) -> GluedEnd {
        GluedEnd {
            site: sites(area)[site],
            area,
        }
    }

    /// Where the path of `frame` starts and ends on the page.
    fn ends(frame: &ConnectorFrame) -> ((f64, f64), (f64, f64)) {
        let (cx, cy) = (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
        let corner = |x: f64, y: f64| {
            let x = if frame.flip_h { -x } else { x };
            let y = if frame.flip_v { -y } else { y };
            let (x, y) = turned((x, y), (frame.rotation / QUARTER) as u8);
            (cx + x, cy + y)
        };
        let (w, h) = (frame.width / 2.0, frame.height / 2.0);
        (corner(-w, -h), corner(w, h))
    }

    #[test]
    fn a_route_is_the_one_powerpoint_writes() {
        for (n, &((i, j), (left, top), runs, adjust, [x, y, width, height], (turn, flips))) in
            MEASURED.iter().enumerate()
        {
            let route = connector_route(
                &glued(START, i),
                &glued(area(left as f64, top as f64, END), j),
            );
            let written = ConnectorRoute {
                runs,
                adjust: adjust.to_vec(),
                frame: ConnectorFrame {
                    x: x as f64,
                    y: y as f64,
                    width: width as f64,
                    height: height as f64,
                    rotation: f64::from(turn) * 60_000.0,
                    flip_h: flips.contains('H'),
                    flip_v: flips.contains('V'),
                },
            };
            assert_eq!(route, written, "row {n}");
        }
    }

    /// A rectangle of 0.6 by 2 in ahead of one of 1.5 by 1 in, right side to right side: the
    /// way round it lies to the left of the connector's own way, and to the right where the two
    /// sites are level (PowerPoint 16.114).
    #[test]
    fn a_shape_ahead_is_gone_round_on_one_side_but_for_level_sites() {
        let start = area(2_286_000.0, 2_971_800.0, (1_371_600.0, 914_400.0));
        for (top, round, height) in [
            (1_691_640.0, 238_889, 822_960.0),
            (2_514_600.0, 9_000_000, 12_700.0),
            (3_337_560.0, -38_889, 822_960.0),
        ] {
            let end = area(6_583_680.0, top, (548_640.0, 1_828_800.0));
            let route = connector_route(&glued(start, 3), &glued(end, 3));
            assert_eq!(route.adjust, [42_105, round, 106_579], "top {top}");
            assert_eq!(route.frame.height, height, "top {top}");
        }
    }

    /// A point faces the other end along the longer side of the box between the two, and has no
    /// box of its own to go round (PowerPoint 16.114, elbows drawn to and from an empty place).
    #[test]
    fn a_free_end_faces_the_other_along_the_longer_side() {
        let faces = |to: (f64, f64)| facing(GluedEnd::free((0.0, 0.0), to).site.angle);
        assert_eq!([(3.0, 2.0), (3.0, -3.0), (0.0, 0.0)].map(faces), [0, 0, 0]);
        assert_eq!([(2.0, 3.0), (-2.0, 3.0)].map(faces), [1, 1]);
        assert_eq!([(-3.0, 2.0), (-3.0, -2.0)].map(faces), [2, 2]);
        assert_eq!([(2.0, -3.0), (0.0, -3.0)].map(faces), [3, 3]);

        let inch = 914_400.0;
        let boxed = area(1.5 * inch, 2.0 * inch, (2.0 * inch, 1.5 * inch));
        let site = |site: usize| glued(boxed, site);
        let to = |end: GluedEnd, (x, y): (f64, f64)| {
            let at = (x * inch, y * inch);
            let free = GluedEnd::free(at, (end.site.x, end.site.y));
            let route = connector_route(&end, &free);
            assert_eq!(ends(&route.frame), ((end.site.x, end.site.y), at));
            (route.runs, route.frame.rotation / QUARTER)
        };
        // From the right side: down into a place far below, straight on into one beside it.
        assert_eq!(to(site(3), (5.0, 6.5)), (2, 0.0));
        assert_eq!(to(site(3), (5.6, 3.4)), (3, 0.0));
        // From the bottom: a step on the way down.
        assert_eq!(to(site(2), (5.0, 6.5)), (3, 3.0));
    }

    #[test]
    fn level_sites_that_face_each_other_are_joined_by_a_straight_line() {
        let route = connector_route(
            &glued(START, 1),
            &glued(area(640_080.0, 3_246_120.0, END), 3),
        );
        assert_eq!((route.runs, route.adjust), (3, vec![50_000]));
        assert_eq!((route.frame.width, route.frame.height), (2_697_480.0, 0.0));
        assert_eq!(
            ends(&route.frame),
            ((3_886_200.0, 3_429_000.0), (1_188_720.0, 3_429_000.0))
        );
    }

    #[test]
    fn elbows_and_curves_are_routed_within_their_family() {
        assert_eq!(routed_family("bentConnector3"), Some(("bentConnector", 3)));
        assert_eq!(
            routed_family("curvedConnector5"),
            Some(("curvedConnector", 5))
        );
        for drawn_from_end_to_end in ["straightConnector1", "line", "curvedUpArrow", "star5"] {
            assert_eq!(routed_family(drawn_from_end_to_end), None);
        }
        // Every preset a route names is one of the standard's.
        for family in ["bentConnector", "curvedConnector"] {
            for runs in 2..=5 {
                assert!(preset(&format!("{family}{runs}")).is_some());
            }
        }
    }

    #[test]
    fn a_site_faces_the_nearest_quarter_and_half_way_the_next() {
        let degrees = |d: f64| facing(d * 60_000.0);
        assert_eq!([0.0, 44.0, 45.0, 90.0].map(degrees), [0, 0, 1, 1]);
        assert_eq!([134.0, 135.0, 224.0, 225.0].map(degrees), [1, 2, 2, 3]);
        assert_eq!([314.0, 315.0, 360.0, -90.0].map(degrees), [3, 0, 0, 3]);
    }

    #[test]
    fn a_box_with_no_turn_of_its_own_joins_its_ends_in_every_quadrant() {
        let start = (1_000.0, 1_000.0);
        for (dx, dy) in [
            (300.0, 200.0),
            (-300.0, 200.0),
            (300.0, -200.0),
            (-300.0, 0.0),
        ] {
            let end = (start.0 + dx, start.1 + dy);
            let span = connector_span(start, end);
            assert_eq!(ends(&span), (start, end), "{dx} {dy}");
            assert_eq!(span.rotation, 0.0);
            for way in 0..4 {
                let site = |(x, y): (f64, f64)| ConnectionSite {
                    x,
                    y,
                    angle: f64::from(way) * QUARTER,
                };
                let leaving = connector_leaving(&site(start), &site(end), 2);
                assert_eq!(ends(&leaving), (start, end), "{dx} {dy} {way}");
                // The box lies on its side where its path leaves up or down.
                let across = leaving.rotation.rem_euclid(FULL / 2.0) == 0.0;
                assert_eq!(across, way % 2 == 0, "{dx} {dy} {way}");
            }
        }
    }

    #[test]
    fn a_box_that_a_turn_is_a_part_of_has_its_sides() {
        let site = |x: f64, y: f64, way: u8| ConnectionSite {
            x,
            y,
            angle: f64::from(way) * QUARTER,
        };
        // One above the other, both facing right: the turn stands past both.
        let around = connector_leaving(&site(0.0, 0.0, 0), &site(0.0, 900_000.0, 0), 3);
        assert_eq!((around.width, around.height), (12_700.0, 900_000.0));
        // Level: the box has no height but where a turn is stated as a part of it.
        let level = |way: u8, runs: usize| {
            connector_leaving(&site(0.0, 0.0, 0), &site(900_000.0, 0.0, way), runs).height
        };
        assert_eq!(level(2, 3), 0.0);
        assert_eq!(level(0, 3), 12_700.0);
        assert_eq!(level(2, 5), 12_700.0);
        assert_eq!(level(2, 2), 0.0);
    }

    #[test]
    fn the_nearest_sites_are_the_first_of_those_equally_near() {
        let from = sites(START);
        // To the right and level: the right site to the left one.
        let right = sites(area(8_000_000.0, 3_246_120.0, END));
        assert_eq!(nearest_sites(&from, &right), Some((3, 1)));
        // Corner to corner of two squares, the bottom is as near the left as the right the top.
        let square = sites(area(0.0, 0.0, (100.0, 100.0)));
        let below = sites(area(200.0, 200.0, (100.0, 100.0)));
        assert_eq!(nearest_sites(&square, &below), Some((2, 1)));
        assert_eq!(nearest_sites(&square, &[]), None);
    }
}
