//! Where a data label stands against the mark it names.
//!
//! Measured in PowerPoint 16.113 for Mac from the PDF's glyph origins on
//! `chart-text.pptx` slides 5 to 11 and 18: labels of 8 to 26.7 pt at each
//! `<c:dLblPos>` on column, bar, line and scatter charts. A label is a box
//! one line high (the face's `usWinAscent` plus `usWinDescent` over its em
//! times the size) and as wide as its text, and its position is the box's
//! edge standing a fixed distance from the mark's edge, whatever the size:
//!
//! * above a mark (`outEnd` of a rising bar, `t`, `inBase` of a rising
//!   bar): the box's bottom [`GAP_ABOVE`] px over the mark;
//! * below a mark (`inEnd` of a rising bar, `b`): the box's top
//!   [`GAP_BELOW`] px under it;
//! * beside a mark (`l`, `r`, and a horizontal bar's `outEnd`, `inEnd`,
//!   `inBase`): the box's edge [`GAP_SIDE`] px from it;
//! * `ctr`: the box centred on the mark.
//!
//! The label of a bar that stands beside others keeps the same distance
//! from the bar's base, on the bar's side of it: of a bar too short for
//! its label the label reaches past the end (`chart-drawing`, `layers`).
//!
//! Over a marker the distance is taken from the marker's own edge. A
//! turned label (`<a:bodyPr rot>`) stands by the turned box's extent,
//! centred across the mark.

use typecore_font::TextMeasurer;
use typecore_model::chart::LabelPosition;
use typecore_text::drawn::label::Anchor;

pub(crate) use disc::Disc;
pub(crate) use fit::{Fit, Level, Rim};
use slice::place_on_slice;
pub(crate) use spread::{LabelBox, LeaderWay, Outside, spread};

use crate::chart::text::{steps_under, whole_points};

mod disc;
mod fit;
mod slice;
mod spread;

/// From the bottom of a label's box to the mark it stands over, px, before
/// [`shift_up`]: the mean of 10 sizes from 8 to 32 px of a column's
/// `outEnd` and of a line's `t`.
pub(crate) const GAP_ABOVE: f64 = 5.9;
/// From the top of a label's box to the mark it hangs under, px, before
/// [`shift_up`]: the mean of a column's `inEnd` and of a line's `b`.
pub(crate) const GAP_BELOW: f64 = 6.1;
/// How far a `ctr` label's box stands under the middle of its mark, px,
/// before [`shift_up`].
const CENTRE_DROP: f64 = 0.15;

/// How far PowerPoint seats a label's box above where a fixed gap puts it,
/// px, by the label's size in px: 10 sizes of 8 to 24 pt, each the same
/// shift in the gap over a mark, the gap under it and the centre. Labels of
/// 8 to 10 pt stand 0.4 to 0.6 px lower, labels of 11 to 18 pt 0.5 to 0.6
/// px higher, and larger ones as the gap says. It is the one deviation the
/// box model has: without it a 10 pt label stood 0.6 px from where it was
/// drawn, with it within 0.2.
const SHIFT_UP: [(f64, f64); 10] = [
    (10.667, -0.42),
    (12.0, -0.43),
    (13.333, -0.58),
    (14.667, 0.6),
    (16.0, 0.54),
    (18.667, 0.49),
    (21.333, 0.49),
    (24.0, 0.06),
    (26.667, 0.2),
    (32.0, -0.25),
];

/// The shift of a label of `size` px, linearly between the measured sizes
/// and held at the ends.
fn shift_up(size: f64) -> f64 {
    let first = SHIFT_UP[0];
    let last = SHIFT_UP[SHIFT_UP.len() - 1];
    if size <= first.0 {
        return first.1;
    }
    for pair in SHIFT_UP.windows(2) {
        let ((s0, v0), (s1, v1)) = (pair[0], pair[1]);
        if size <= s1 {
            return v0 + (v1 - v0) * (size - s0) / (s1 - s0);
        }
    }
    last.1
}
/// From a label's left or right edge to the mark beside it, px: 8.03 in
/// every bar and marker position measured.
pub(crate) const GAP_SIDE: f64 = 8.03;

/// A label's text and the box it takes, in px.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelGeom {
    /// The width of the text.
    pub width: f64,
    /// From the top of the line box to the baseline.
    pub ascent: f64,
    /// From the baseline to the bottom of the line box.
    pub descent: f64,
    /// The turn, degrees clockwise.
    pub turn: f64,
    /// The size, px.
    pub size: f64,
    /// How many lines the text runs to, each [`Self::ascent`] plus
    /// [`Self::descent`] under the one before.
    pub lines: usize,
}

impl LabelGeom {
    /// The geometry of `width` px of text at `size` px in `faces` (Latin
    /// and East Asian), turned by `turn` degrees. The face's win ascent and
    /// descent come from the measurer's line height and its ascender share
    /// of the 1.2 em line.
    pub(crate) fn new(
        width: f64,
        size: f64,
        (face, ea): (Option<&str>, Option<&str>),
        turn: f64,
        measurer: &dyn TextMeasurer,
    ) -> Self {
        let line = measurer.get_line_height_ratio(face, ea);
        let ascent = line * measurer.get_ascender_ratio(face, ea) / 1.2;
        Self {
            width,
            ascent: steps_under(ascent, size) * size,
            descent: steps_under(line - ascent, size) * size,
            turn,
            size,
            lines: 1,
        }
    }

    /// The same label over `lines` lines.
    pub(crate) fn with_lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// The pitch from one line's baseline to the next.
    pub(crate) fn pitch(&self) -> f64 {
        self.ascent + self.descent
    }

    fn height(&self) -> f64 {
        self.pitch() * self.lines as f64
    }

    /// The width and height of the turned box.
    pub(crate) fn extent(&self) -> (f64, f64) {
        let t = self.turn.to_radians();
        let (c, s) = (libm::cos(t).abs(), libm::sin(t).abs());
        (
            self.width * c + self.height() * s,
            self.width * s + self.height() * c,
        )
    }

    fn turned(&self) -> bool {
        self.turn.abs() > f64::EPSILON
    }

    /// How far the text stands over the middle of its box, px.
    pub(crate) fn raised(&self) -> f64 {
        shift_up(self.size)
    }

    /// Half the width and the height of the label's box, [`BOX_ROOM`] larger than its text.
    pub(crate) fn half_box(&self) -> (f64, f64) {
        let (w, h) = self.extent();
        (w / 2.0 + BOX_ROOM.0, h / 2.0 + BOX_ROOM.1)
    }
}

/// How far the box of a label reaches past its text to the sides, px, and over and under its lines.
const BOX_ROOM: (f64, f64) = (4.0, 2.0);

/// How far under the middle of its box the lines of a slice's label stand, px.
pub(crate) const LINES_DROP: f64 = 0.65;
/// How far across a ring's width a leader line starts from its inner edge.
const LEADER_RING_SHARE: f64 = 0.3;

/// Where the leader line of a slice's label runs, px.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SliceLeader {
    /// Its start on the slice.
    pub from: (f64, f64),
    /// From the level stroke's end to the label's text.
    pub gap: f64,
    /// How far under the middle of the label's lines the level stroke runs.
    pub drop: f64,
}

/// The mark a label names.
#[derive(Clone, Debug)]
pub(crate) enum Host {
    /// A segment of a vertical bar: `tip` is the end of the value's
    /// extent and `base` the other end, as y.
    Column {
        x: f64,
        tip: f64,
        base: f64,
        stacked: bool,
    },
    /// A segment of a horizontal bar, `tip` and `base` as x.
    Bar {
        y: f64,
        tip: f64,
        base: f64,
        stacked: bool,
    },
    /// A point: a marker of `radius` px (0 for none) or a bubble.
    Point { x: f64, y: f64, radius: f64 },
    /// A vertex of a radar series: a marker of `radius` px, and `out`,
    /// where the middle of its label stands by default.
    Spoke {
        x: f64,
        y: f64,
        radius: f64,
        out: (f64, f64),
    },
    /// An area's band at `x`, from `top` to `bottom`.
    Band { x: f64, top: f64, bottom: f64 },
    /// A pie or doughnut slice about `(cx, cy)`, from the radius `inner`
    /// to `outer`, its middle at the angle `mid` and its sweep `sweep`
    /// (radians, as the slice's path is drawn: from the positive x axis
    /// toward the positive y axis).
    Slice {
        cx: f64,
        cy: f64,
        inner: f64,
        outer: f64,
        mid: f64,
        sweep: f64,
    },
    /// A slice of a 3D pie.
    Disc(Box<Disc>),
}

impl Host {
    /// The leader line of a slice's label: from its rim, or from a third of the way across a
    /// ring. `None` for any other mark.
    pub(crate) fn slice_leader(&self) -> Option<SliceLeader> {
        match *self {
            Self::Slice {
                cx,
                cy,
                inner,
                outer,
                mid,
                ..
            } => {
                let at = if inner > 0.0 {
                    inner + LEADER_RING_SHARE * (outer - inner)
                } else {
                    outer
                };
                Some(SliceLeader {
                    from: (cx + at * libm::cos(mid), cy + at * libm::sin(mid)),
                    gap: 2.0,
                    drop: 2.8,
                })
            }
            Self::Disc(ref disc) => Some(disc.leader()),
            _ => None,
        }
    }

    /// What the label of `g` stands against where it is to find its own place (`bestFit`, or `pos`
    /// left out) and its slice holds none for it.
    pub(crate) fn outside(&self, pos: Option<LabelPosition>, g: &LabelGeom) -> Option<Outside> {
        if pos.unwrap_or_else(|| self.default_position()) != LabelPosition::BestFit {
            return None;
        }
        match self {
            Self::Slice { .. } => slice::outside(self, g.half_box()),
            Self::Disc(disc) => disc.outside(g.half_box()),
            _ => None,
        }
    }

    /// Where a label stands that states no position: a clustered bar's
    /// at its end outside, a stacked bar's and an area's in the middle,
    /// a point's to the right.
    fn default_position(&self) -> LabelPosition {
        match self {
            Self::Column { stacked, .. } | Self::Bar { stacked, .. } => {
                if *stacked {
                    LabelPosition::Ctr
                } else {
                    LabelPosition::OutEnd
                }
            }
            Self::Point { .. } => LabelPosition::R,
            Self::Spoke { .. } => LabelPosition::OutEnd,
            Self::Band { .. } => LabelPosition::Ctr,
            Self::Slice { inner, .. } if *inner > 0.0 => LabelPosition::Ctr,
            Self::Slice { .. } | Self::Disc(_) => LabelPosition::BestFit,
        }
    }
}

/// Where a label's text is drawn: its anchor, its baseline, and the turn
/// about the point `(centre.0, centre.1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub x: f64,
    pub y: f64,
    pub anchor: Anchor,
    /// The label box's centre, which a turned label turns about.
    pub centre: (f64, f64),
}

impl Placed {
    /// The same label with the middle of its box at `(x, y)`.
    pub(crate) fn about(self, (x, y): (f64, f64)) -> Self {
        Self {
            x: self.x + x - self.centre.0,
            y: self.y + y - self.centre.1,
            centre: (x, y),
            ..self
        }
    }
}

/// A label standing with its box's bottom at `bottom` and centred on `x`.
fn above(x: f64, bottom: f64, g: &LabelGeom) -> Placed {
    let (_, h) = g.extent();
    centred(x, bottom - shift_up(g.size) - h / 2.0, g)
}

/// A label standing with its box's top at `top` and centred on `x`.
fn below(x: f64, top: f64, g: &LabelGeom) -> Placed {
    let (_, h) = g.extent();
    centred(x, top - shift_up(g.size) + h / 2.0, g)
}

/// A label standing with its box's left edge at `left`, centred on `y`.
fn right_of(left: f64, y: f64, g: &LabelGeom) -> Placed {
    if g.turned() {
        let (w, _) = g.extent();
        return on_mark(left + w / 2.0, y, g);
    }
    let mut at = on_mark(left, y, g);
    at.anchor = Anchor::Start;
    at.x = left;
    at.centre.0 = left + g.width / 2.0;
    at
}

/// A label standing with its box's right edge at `right`, centred on `y`.
fn left_of(right: f64, y: f64, g: &LabelGeom) -> Placed {
    if g.turned() {
        let (w, _) = g.extent();
        return on_mark(right - w / 2.0, y, g);
    }
    let mut at = on_mark(right, y, g);
    at.anchor = Anchor::End;
    at.x = right;
    at.centre.0 = right - g.width / 2.0;
    at
}

/// A label whose box is centred on `(x, y)` over a slice.
fn on_slice(x: f64, y: f64, g: &LabelGeom) -> Placed {
    centred(x, y, g)
}

/// A label whose box is centred on a mark at `(x, y)`.
fn on_mark(x: f64, y: f64, g: &LabelGeom) -> Placed {
    centred(x, y + CENTRE_DROP - shift_up(g.size), g)
}

/// A label whose box is centred on `(x, y)`.
fn centred(x: f64, y: f64, g: &LabelGeom) -> Placed {
    Placed {
        x,
        y: y + g.ascent - g.height() / 2.0,
        anchor: Anchor::Middle,
        centre: (x, y),
    }
}

/// A label whose box is centred on `(x, y)`, a place on a radar chart's spoke: the first baseline
/// stands a whole number of points under the top of the box, as those of tick labels do.
fn on_spoke(x: f64, y: f64, g: &LabelGeom) -> Placed {
    let mut at = centred(x, y, g);
    at.y += whole_points(g.ascent) - g.ascent;
    at
}

/// Where the label of `g` stands at `pos` (the host's own when `None`).
pub(crate) fn place(host: &Host, pos: Option<LabelPosition>, g: &LabelGeom) -> Placed {
    let pos = pos.unwrap_or_else(|| host.default_position());
    match *host {
        Host::Column {
            x,
            tip,
            base,
            stacked,
        } => {
            let rising = tip <= base;
            let at_base = if rising {
                above(x, base - GAP_ABOVE, g)
            } else {
                below(x, base + GAP_BELOW, g)
            };
            // `outer` stands past the end of the value's extent and
            // `inner` within it; a negative bar's end is its bottom.
            let at = match (pos, rising) {
                (LabelPosition::OutEnd | LabelPosition::BestFit, true)
                | (LabelPosition::T, _)
                | (LabelPosition::InEnd, false) => above(x, tip - GAP_ABOVE, g),
                (LabelPosition::OutEnd | LabelPosition::BestFit, false)
                | (LabelPosition::B, _)
                | (LabelPosition::InEnd, true) => below(x, tip + GAP_BELOW, g),
                (LabelPosition::InBase, _) => at_base,
                (LabelPosition::Ctr | LabelPosition::L | LabelPosition::R, _) => {
                    on_mark(x, f64::midpoint(tip, base), g)
                }
            };
            match (stacked, rising) {
                (true, _) => at,
                (_, true) => at.about((at.centre.0, at.centre.1.min(at_base.centre.1))),
                (_, false) => at.about((at.centre.0, at.centre.1.max(at_base.centre.1))),
            }
        }
        Host::Bar {
            y,
            tip,
            base,
            stacked,
        } => {
            let growing = tip >= base;
            let at_base = if growing {
                right_of(base + GAP_SIDE, y, g)
            } else {
                left_of(base - GAP_SIDE, y, g)
            };
            let at = match pos {
                LabelPosition::OutEnd | LabelPosition::BestFit | LabelPosition::R => {
                    if growing {
                        right_of(tip + GAP_SIDE, y, g)
                    } else {
                        left_of(tip - GAP_SIDE, y, g)
                    }
                }
                LabelPosition::InEnd | LabelPosition::L => {
                    if growing {
                        left_of(tip - GAP_SIDE, y, g)
                    } else {
                        right_of(tip + GAP_SIDE, y, g)
                    }
                }
                LabelPosition::InBase => at_base,
                LabelPosition::Ctr | LabelPosition::T | LabelPosition::B => {
                    on_mark(f64::midpoint(tip, base), y, g)
                }
            };
            match (stacked, growing) {
                (true, _) => at,
                (_, true) => at.about((at.centre.0.max(at_base.centre.0), at.centre.1)),
                (_, false) => at.about((at.centre.0.min(at_base.centre.0), at.centre.1)),
            }
        }
        Host::Spoke { out: (x, y), .. }
            if matches!(pos, LabelPosition::OutEnd | LabelPosition::BestFit) =>
        {
            on_spoke(x, y, g)
        }
        Host::Point { x, y, radius } | Host::Spoke { x, y, radius, .. } => match pos {
            LabelPosition::T | LabelPosition::OutEnd | LabelPosition::BestFit => {
                above(x, y - radius - GAP_ABOVE, g)
            }
            LabelPosition::B | LabelPosition::InEnd => below(x, y + radius + GAP_BELOW, g),
            LabelPosition::L => left_of(x - radius - GAP_SIDE, y, g),
            LabelPosition::R | LabelPosition::InBase => right_of(x + radius + GAP_SIDE, y, g),
            LabelPosition::Ctr => on_mark(x, y, g),
        },
        Host::Band { x, top, bottom } => on_mark(x, f64::midpoint(top, bottom), g),
        Host::Slice { .. } => place_on_slice(host, pos, g),
        Host::Disc(ref disc) => disc.place(pos, g),
    }
}

#[cfg(test)]
mod tests;
