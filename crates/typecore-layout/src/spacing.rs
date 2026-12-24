//! The space a container keeps between its items and inside its frame, as an editor shows it:
//! the gaps and the padding the container was laid out with, and the band each gap covers.

use std::ops::Range;

use taffy::style::ExpandedLengthPercentage;
use taffy::{Layout, LengthPercentage, Style};

use crate::{Arrangement, Axis, Frame, GridTracks, Laid};

/// The gaps and the padding a container was laid out with, in whole EMU.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spacing {
    /// Between items side by side (`column-gap`) and between items one under the next
    /// (`row-gap`).
    pub gap: (i64, i64),
    /// Inside the frame: top, right, bottom, left.
    pub padding: [i64; 4],
}

/// The band between two neighbouring items, lines or tracks of a container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GapBand {
    /// The axis the two stand apart along: [`Axis::Row`] for two items side by side.
    pub axis: Axis,
    /// The band between their facing edges, or, where they overlap, the part both cover.
    pub area: Frame,
    /// Whether the second starts before the first ends.
    pub overlaps: bool,
}

impl Spacing {
    /// The spacing of the container of `style` taffy laid out as `laid`. A gap written as a
    /// percent is one of the room inside the padding.
    pub(crate) fn of(style: &Style, laid: &Layout) -> Self {
        let whole = |v: f64| v.round_ties_even() as i64;
        let (p, b) = (&laid.padding, &laid.border);
        let room = (
            laid.size.width - p.left - p.right - b.left - b.right,
            laid.size.height - p.top - p.bottom - b.top - b.bottom,
        );
        let length = |v: LengthPercentage, room: f32| match v.expand() {
            ExpandedLengthPercentage::Length(l) => whole(f64::from(l)),
            ExpandedLengthPercentage::Percent(share) => whole(f64::from(share * room.max(0.0))),
        };
        Spacing {
            gap: (
                length(style.gap.width, room.0),
                length(style.gap.height, room.1),
            ),
            padding: [p.top, p.right, p.bottom, p.left].map(|v| whole(f64::from(v))),
        }
    }

    /// The gap between items that stand apart along `axis`.
    #[must_use]
    pub fn along(&self, axis: Axis) -> i64 {
        axis.of(self.gap)
    }

    /// The padding at both ends of `axis` together.
    #[must_use]
    pub fn padded(&self, axis: Axis) -> i64 {
        let [top, right, bottom, left] = self.padding;
        axis.of((left + right, top + bottom))
    }
}

/// The lines of a flow along `axis` among the frames `items` its children take, in the order
/// they are written. A wrapping flow starts a new line at a child that does not go on along
/// it: one that begins no farther than the child before it, or that stands under that child,
/// as a short centred line does under a longer one.
pub(crate) fn lines(items: &[Frame], axis: Axis, reverse: bool, wraps: bool) -> Vec<Range<usize>> {
    let along = |f: &Frame| match (f.span(axis), reverse) {
        ((from, to), true) => (-to, -from),
        (span, false) => span,
    };
    let across = |f: &Frame| f.span(axis.other());
    let goes_on = |a: &Frame, b: &Frame| {
        let ((from, to), (next, _)) = (along(a), along(b));
        // After a child of no length the next one begins at the same place.
        let past = next > from || (from == to && next == from);
        let (beside, below) = (across(a), across(b));
        let apart = beside.1 <= below.0 || below.1 <= beside.0;
        past && !(apart && next < to)
    };
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, pair) in items.windows(2).enumerate() {
        if wraps && !goes_on(&pair[0], &pair[1]) {
            lines.push(start..i + 1);
            start = i + 1;
        }
    }
    lines.push(start..items.len());
    lines
}

/// The items of a flex container in the order they are written, and the lines they stand in.
struct Flow {
    axis: Axis,
    items: Vec<Frame>,
    lines: Vec<Range<usize>>,
}

/// The band between the extents `a` and `b` along `axis`, `across` the extent it covers the
/// other way.
fn band(axis: Axis, a: (i64, i64), b: (i64, i64), across: (i64, i64)) -> GapBand {
    let (first, second) = if a.0 + a.1 <= b.0 + b.1 {
        (a, b)
    } else {
        (b, a)
    };
    let (from, to) = (first.1.min(second.0), first.1.max(second.0));
    let area = match axis {
        Axis::Row => Frame {
            x: from,
            y: across.0,
            cx: to - from,
            cy: across.1 - across.0,
        },
        Axis::Column => Frame {
            x: across.0,
            y: from,
            cx: across.1 - across.0,
            cy: to - from,
        },
    };
    GapBand {
        axis,
        area,
        overlaps: second.0 < first.1,
    }
}

/// The smallest extent holding every one of `spans`; `None` for none.
fn covering(spans: impl IntoIterator<Item = (i64, i64)>) -> Option<(i64, i64)> {
    spans
        .into_iter()
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
}

impl<K: Ord + Clone> Laid<K> {
    /// The room inside the padding of `container`; `None` for a key that names no container.
    #[must_use]
    pub fn content(&self, container: &K) -> Option<Frame> {
        let frame = self.frames.get(container)?;
        let [top, right, bottom, left] = self.nodes.get(container)?.spacing?.padding;
        Some(Frame {
            x: frame.x + left,
            y: frame.y + top,
            cx: (frame.cx - left - right).max(0),
            cy: (frame.cy - top - bottom).max(0),
        })
    }

    /// The flow of the flex container `container`; `None` for any other key.
    fn flow(&self, container: &K) -> Option<Flow> {
        let node = self.nodes.get(container)?;
        let Arrangement::Flex {
            axis,
            reverse,
            wrap,
        } = node.arrangement
        else {
            return None;
        };
        let items: Vec<Frame> = node
            .children
            .iter()
            .filter(|c| self.nodes.get(*c).is_some_and(|n| n.in_flow))
            .filter_map(|c| self.frames.get(c).copied())
            .collect();
        Some(Flow {
            axis,
            lines: lines(&items, axis, reverse, wrap),
            items,
        })
    }

    /// How many items of `container` stand side by side at the most: those of a row's longest
    /// line, a column's lines, a grid's columns. One for block flow, a container with no items
    /// and a key that names no container.
    #[must_use]
    pub fn abreast(&self, container: &K) -> usize {
        let across = match self.flow(container) {
            Some(flow) => match flow.axis {
                Axis::Row => flow.lines.iter().map(Range::len).max(),
                Axis::Column => Some(flow.lines.len()),
            },
            None => self.grids.get(container).map(|g| g.columns.len()),
        };
        across.unwrap_or_default().max(1)
    }

    /// The band of every gap of `container`: between the neighbouring items of a flex
    /// container's lines and between its lines, and between the neighbouring columns and rows
    /// of a grid. None for a container with no gaps (block flow) and a key that names no
    /// container.
    #[must_use]
    pub fn gaps(&self, container: &K) -> Vec<GapBand> {
        let Some(Flow { axis, items, lines }) = self.flow(container) else {
            return self
                .grids
                .get(container)
                .map(GridTracks::gaps)
                .unwrap_or_default();
        };
        let Some(content) = self.content(container) else {
            return Vec::new();
        };
        let other = axis.other();
        let along: Vec<(i64, i64)> = items.iter().map(|f| f.span(axis)).collect();
        let across: Vec<(i64, i64)> = match lines.len() {
            1 => vec![content.span(other)],
            _ => lines
                .iter()
                .filter_map(|line| covering(items[line.clone()].iter().map(|f| f.span(other))))
                .collect(),
        };
        let within = lines.iter().zip(&across).flat_map(|(line, across)| {
            along[line.clone()]
                .windows(2)
                .map(|pair| band(axis, pair[0], pair[1], *across))
                .collect::<Vec<_>>()
        });
        let between = across
            .windows(2)
            .map(|pair| band(other, pair[0], pair[1], content.span(axis)));
        within.chain(between).collect()
    }
}

impl<K: Ord + Clone> Laid<K> {
    /// The length a gap of `container` between items that stand apart along `axis` has to be
    /// longer than, so that each item begins after the one before it: the shortest item along a
    /// flow, the narrowest line across it and the shortest column or row of a grid, taken away
    /// from nothing. None where no two stand apart that way, and for a container with no gaps.
    #[must_use]
    pub fn gap_limit(&self, container: &K, axis: Axis) -> Option<i64> {
        let lengths: Vec<i64> = match self.flow(container) {
            Some(flow) if flow.axis == axis => {
                if flow.lines.iter().all(|line| line.len() < 2) {
                    return None;
                }
                flow.items.iter().map(|f| long(f.span(axis))).collect()
            }
            Some(flow) => {
                let spans = |line: &Range<usize>| {
                    covering(flow.items[line.clone()].iter().map(|f| f.span(axis)))
                };
                flow.lines.iter().filter_map(spans).map(long).collect()
            }
            None => {
                let tracks = self.grids.get(container)?.along(axis);
                tracks.iter().copied().map(long).collect()
            }
        };
        let shortest = lengths.iter().min().filter(|_| lengths.len() > 1);
        shortest.map(|shortest| -shortest)
    }

    /// The axes along which the gap of `container` is no longer than [`Laid::gap_limit`], each
    /// with that limit: an item there begins where the one before it does, or before it.
    #[must_use]
    pub fn gaps_below_limit(&self, container: &K) -> Vec<(Axis, i64)> {
        let spacing = self.nodes.get(container).and_then(|node| node.spacing);
        let below = |axis| {
            let limit = self.gap_limit(container, axis)?;
            // A gap of nothing between items of no length is no overlap.
            let gap = spacing?.along(axis);
            (gap < 0 && gap <= limit).then_some((axis, limit))
        };
        [Axis::Row, Axis::Column]
            .into_iter()
            .filter_map(below)
            .collect()
    }
}

/// How long an extent is.
fn long((from, to): (i64, i64)) -> i64 {
    to - from
}

impl GridTracks {
    /// The bands between its neighbouring columns, then between its neighbouring rows.
    #[must_use]
    pub fn gaps(&self) -> Vec<GapBand> {
        let extent = |tracks: &[(i64, i64)]| covering(tracks.iter().copied()).unwrap_or_default();
        let (wide, tall) = (extent(&self.columns), extent(&self.rows));
        let bands = |axis, tracks: &[(i64, i64)], across| {
            tracks
                .windows(2)
                .map(|pair| band(axis, pair[0], pair[1], across))
                .collect::<Vec<_>>()
        };
        let mut out = bands(Axis::Row, &self.columns, tall);
        out.extend(bands(Axis::Column, &self.rows, wide));
        out
    }
}

impl Frame {
    /// Its extent along `axis`.
    #[must_use]
    pub fn span(&self, axis: Axis) -> (i64, i64) {
        match axis {
            Axis::Row => (self.x, self.x + self.cx),
            Axis::Column => (self.y, self.y + self.cy),
        }
    }
}
