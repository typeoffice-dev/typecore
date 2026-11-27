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
//! Over a marker the distance is taken from the marker's own edge. A
//! turned label (`<a:bodyPr rot>`) stands by the turned box's extent,
//! centred across the mark.

use slideglance_font::TextMeasurer;
use typecore_model::chart::LabelPosition;
use typecore_text::drawn::label::Anchor;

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

/// From a pie slice's rim to the box of a label drawn outside it, px
/// (8.8 at 8 to 24 pt, within 1.1).
pub(crate) const SLICE_GAP_OUT: f64 = 8.8;
/// From the rim to the box of an `inEnd` label (7.5, within 1.2).
pub(crate) const SLICE_PAD_IN: f64 = 7.5;
/// From the rim to the box of a `bestFit` label that fits inside the slice
/// (5.5, within 1.2).
pub(crate) const SLICE_PAD_BEST_FIT: f64 = 5.5;

/// Where a box outside a pie's rim hangs off the rim point at its slice's
/// middle, `(across, along the page)` in px, by the slice's quadrant: from
/// the point to the box's near vertical edge and to its near horizontal
/// one. 26 labels of 1 to 3 lines at 8 to 24 pt on four slices held to
/// within 0.4 px of each, except across of the lower left (6.6 to 9.4)
/// (`chart-text.pptx` slides 10, 12).
const SLICE_CORNER_UR: (f64, f64) = (8.6, 5.2);
const SLICE_CORNER_LR: (f64, f64) = (8.0, 6.6);
const SLICE_CORNER_LL: (f64, f64) = (9.3, 1.5);
const SLICE_CORNER_UL: (f64, f64) = (9.3, 0.7);
/// Below this share of the slice's middle along the smaller axis the
/// outside label stands off along it, and from this plus
/// [`SLICE_CORNER_SPAN`] on it hangs by its corner.
const SLICE_CORNER_FROM: f64 = 0.2;
const SLICE_CORNER_SPAN: f64 = 0.3;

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
            ascent: ascent * size,
            descent: (line - ascent) * size,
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
}

/// The mark a label names.
#[derive(Clone, Copy, Debug)]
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
    /// A vertex of a radar series, on the spoke running out at `angle`
    /// (radians, as the spokes are drawn): its label stands outward of it
    /// by default, above, below or beside it as the spoke points.
    Spoke {
        x: f64,
        y: f64,
        radius: f64,
        angle: f64,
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
}

impl Host {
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
            Self::Spoke { angle, .. } => {
                let (dx, dy) = (libm::cos(*angle), libm::sin(*angle));
                if dx.abs() >= dy.abs() {
                    if dx >= 0.0 {
                        LabelPosition::R
                    } else {
                        LabelPosition::L
                    }
                } else if dy < 0.0 {
                    LabelPosition::T
                } else {
                    LabelPosition::B
                }
            }
            Self::Band { .. } => LabelPosition::Ctr,
            Self::Slice { inner, .. } if *inner > 0.0 => LabelPosition::Ctr,
            Self::Slice { .. } => LabelPosition::BestFit,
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

/// Where the label of `g` stands at `pos` (the host's own when `None`).
pub(crate) fn place(host: &Host, pos: Option<LabelPosition>, g: &LabelGeom) -> Placed {
    let pos = pos.unwrap_or_else(|| host.default_position());
    match *host {
        Host::Column { x, tip, base, .. } => {
            let rising = tip <= base;
            // `outer` stands past the end of the value's extent and
            // `inner` within it; a negative bar's end is its bottom.
            match (pos, rising) {
                (LabelPosition::OutEnd | LabelPosition::BestFit, true)
                | (LabelPosition::T, _)
                | (LabelPosition::InEnd, false) => above(x, tip - GAP_ABOVE, g),
                (LabelPosition::OutEnd | LabelPosition::BestFit, false)
                | (LabelPosition::B, _)
                | (LabelPosition::InEnd, true) => below(x, tip + GAP_BELOW, g),
                (LabelPosition::InBase, true) => above(x, base - GAP_ABOVE, g),
                (LabelPosition::InBase, false) => below(x, base + GAP_BELOW, g),
                (LabelPosition::Ctr | LabelPosition::L | LabelPosition::R, _) => {
                    on_mark(x, f64::midpoint(tip, base), g)
                }
            }
        }
        Host::Bar { y, tip, base, .. } => {
            let growing = tip >= base;
            match pos {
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
                LabelPosition::InBase => {
                    if growing {
                        right_of(base + GAP_SIDE, y, g)
                    } else {
                        left_of(base - GAP_SIDE, y, g)
                    }
                }
                LabelPosition::Ctr | LabelPosition::T | LabelPosition::B => {
                    on_mark(f64::midpoint(tip, base), y, g)
                }
            }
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
    }
}

/// Where the label of `g` stands against a pie or doughnut slice
/// ([`Host::Slice`]).
fn place_on_slice(host: &Host, pos: LabelPosition, g: &LabelGeom) -> Placed {
    let Host::Slice {
        cx,
        cy,
        inner,
        outer,
        mid,
        sweep,
    } = *host
    else {
        return centred(0.0, 0.0, g);
    };
    let (dx, dy) = (libm::cos(mid), libm::sin(mid));
    let (w, h) = g.extent();
    // How far the box reaches from its centre along the slice's
    // middle, and across it.
    let along = dx.abs() * w / 2.0 + dy.abs() * h / 2.0;
    let across = dy.abs() * w + dx.abs() * h;
    let ring = f64::midpoint(inner, outer);
    // Outside the rim a box hangs off the rim point at the slice's
    // middle by its nearest corner, a fixed gap from it in each
    // direction that depends on the quadrant. Near the vertical
    // and the horizontal it stands off along the slice's middle.
    let outside = |at: f64| {
        let radial = (cx + at * dx, cy + at * dy);
        let (gap_x, gap_y) = match (dx >= 0.0, dy >= 0.0) {
            (true, false) => SLICE_CORNER_UR,
            (true, true) => SLICE_CORNER_LR,
            (false, true) => SLICE_CORNER_LL,
            (false, false) => SLICE_CORNER_UL,
        };
        let rim = (cx + outer * dx, cy + outer * dy);
        let corner = (
            rim.0 + dx.signum() * (w / 2.0 + gap_x),
            rim.1 + dy.signum() * (h / 2.0 + gap_y),
        );
        let weight =
            ((dx.abs().min(dy.abs()) - SLICE_CORNER_FROM) / SLICE_CORNER_SPAN).clamp(0.0, 1.0);
        (
            radial.0 + weight * (corner.0 - radial.0),
            radial.1 + weight * (corner.1 - radial.1),
        )
    };
    let outer_at = outer + SLICE_GAP_OUT + along;
    let centre = match pos {
        _ if inner > 0.0 => {
            let d = ring;
            (cx + d * dx, cy + d * dy)
        }
        LabelPosition::OutEnd => outside(outer_at),
        LabelPosition::InEnd => {
            let d = outer - SLICE_PAD_IN - along;
            (cx + d * dx, cy + d * dy)
        }
        LabelPosition::BestFit => {
            let inside = outer - SLICE_PAD_BEST_FIT - along;
            if 2.0 * inside * libm::sin(sweep / 2.0) >= across {
                (cx + inside * dx, cy + inside * dy)
            } else {
                outside(outer_at)
            }
        }
        _ => (cx + ring * dx, cy + ring * dy),
    };
    on_slice(centre.0, centre.1, g)
}

#[cfg(test)]
mod tests;
