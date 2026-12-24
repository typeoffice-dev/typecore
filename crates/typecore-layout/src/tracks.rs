//! The tracks of a grid as its container writes them, and what a change of one of them comes to:
//! the border between two moved, a track added, a track taken away.
//!
//! An answer reads the one grid it is about. The lengths it is worked out from are those the
//! tracks were laid out at.

use std::collections::BTreeSet;
use std::mem;
use std::ops::Range;

use taffy::style::{
    ExpandedMaxTrackSizingFunction as Most, ExpandedMinTrackSizingFunction as Least,
};
use taffy::{
    GridTemplateComponent, GridTemplateRepetition, RepetitionCount, Style, TrackSizingFunction,
};

use crate::{Axis, CellBlock, GridTracks, Laid};

/// How long a track is written to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackSize {
    /// A share of the room the other tracks leave, in ten-thousandths of an `fr`. It is never
    /// shorter than what it holds unless `narrows` (`minmax(0, 1fr)`).
    Share {
        parts: i64,
        narrows: bool,
    },
    /// A length, in EMU.
    Length(i64),
    /// A share of the grid's room, in ten-thousandths of a percent.
    Percent(i64),
    /// As long as what it holds, and longer where the grid has room to spare (`auto`).
    Content,
    /// As long as what it holds at its narrowest (`min-content`) or its widest (`max-content`).
    Narrowest,
    Widest,
    /// A size with bounds of its own, which only the source states.
    Bounded,
}

/// How finely a share and a percent are counted.
const PARTS: f64 = 10_000.0;
/// What a dragged share is written in: hundredths of an `fr`.
const SHARE_STEP: i64 = 100;
/// The shortest a border leaves the track on either side of it: a tenth of a centimetre.
const SHORTEST: i64 = 36_000;

impl TrackSize {
    /// One part of the room the other tracks leave (`1fr`).
    pub const ONE: TrackSize = TrackSize::Share {
        parts: PARTS as i64,
        narrows: false,
    };

    fn of(track: TrackSizingFunction) -> Self {
        let parts = |v: f32| whole(f64::from(v) * PARTS);
        match (track.min.expand(), track.max.expand()) {
            (Least::Auto, Most::Fr(share)) => TrackSize::Share {
                parts: parts(share),
                narrows: false,
            },
            (Least::Length(0.0), Most::Fr(share)) => TrackSize::Share {
                parts: parts(share),
                narrows: true,
            },
            (Least::Length(least), Most::Length(most)) if least == most => {
                TrackSize::Length(whole(f64::from(most)))
            }
            (Least::Percent(least), Most::Percent(most)) if least == most => {
                TrackSize::Percent(parts(most * 100.0))
            }
            (Least::Auto, Most::Auto) => TrackSize::Content,
            (Least::MinContent, Most::MinContent) => TrackSize::Narrowest,
            (Least::MaxContent, Most::MaxContent) => TrackSize::Widest,
            _ => TrackSize::Bounded,
        }
    }

    /// Its size at `to` EMU in place of the `from` it was laid out at. A share stays as it is
    /// unless others `divide` the room with it, as it takes whatever is left.
    fn at(self, from: i64, to: i64, divide: bool) -> Self {
        let scaled = |v: i64| whole(v as f64 * to as f64 / from.max(1) as f64);
        match self {
            TrackSize::Share { .. } if !divide => self,
            TrackSize::Share { parts, narrows } => TrackSize::Share {
                parts: stepped(scaled(parts)),
                narrows,
            },
            TrackSize::Percent(share) => TrackSize::Percent(scaled(share)),
            _ => TrackSize::Length(to),
        }
    }
}

fn whole(v: f64) -> i64 {
    v.round_ties_even() as i64
}

/// `parts` on whole hundredths of an `fr`, never none.
fn stepped(parts: i64) -> i64 {
    whole(parts as f64 / SHARE_STEP as f64).max(1) * SHARE_STEP
}

/// The tracks of an axis as the container of a grid states them.
pub(crate) struct Written {
    pub sizes: Vec<TrackSize>,
    /// Whether the list can be written again from `sizes`.
    pub listed: bool,
}

impl Written {
    /// The sizes along `axis` of the `count` tracks of a grid of `style`, the `stated` ones
    /// among them stated by the container and the others made by its items.
    pub(crate) fn of(style: &Style, axis: Axis, stated: &Range<usize>, count: usize) -> Self {
        let (template, names, auto) = match axis {
            Axis::Row => (
                &style.grid_template_columns,
                &style.grid_template_column_names,
                &style.grid_auto_columns,
            ),
            Axis::Column => (
                &style.grid_template_rows,
                &style.grid_template_row_names,
                &style.grid_auto_rows,
            ),
        };
        let mut sizes = Vec::with_capacity(count);
        let mut plain =
            style.grid_template_areas.is_none() && names.iter().all(|line| line.is_empty());
        for component in template {
            match component {
                GridTemplateComponent::Single(track) => sizes.push(TrackSize::of(*track)),
                GridTemplateComponent::Repeat(GridTemplateRepetition {
                    count: RepetitionCount::Count(times),
                    tracks,
                    line_names,
                }) => {
                    plain &= line_names.iter().all(|line| line.is_empty());
                    for _ in 0..*times {
                        sizes.extend(tracks.iter().map(|track| TrackSize::of(*track)));
                    }
                }
                GridTemplateComponent::Repeat(_) => plain = false,
            }
        }
        plain &= sizes.len() == stated.len() && !sizes.contains(&TrackSize::Bounded);
        if !plain {
            sizes = vec![TrackSize::Bounded; stated.len()];
        }
        let made = |n: usize| match auto.len() {
            0 => TrackSize::Content,
            of => TrackSize::of(auto[n % of]),
        };
        // The tracks before the stated ones take the sizes from the last backwards.
        let before = (0..stated.start).rev().map(|n| match auto.len() {
            0 => TrackSize::Content,
            of => made(of - 1 - n % of),
        });
        let after = (0..count.saturating_sub(stated.end)).map(made);
        Written {
            sizes: before.chain(sizes).chain(after).collect(),
            listed: plain,
        }
    }
}

/// What a grid comes to with a track more or a track less.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracksChanged<K> {
    /// The tracks the container states along the axis changed; none where it states the same as
    /// before.
    pub list: Option<Vec<TrackSize>>,
    /// The cells each item stands in, in the order the items are written; an item that stood in
    /// no track but the one taken away is in `left` instead.
    pub stands: Vec<(K, CellBlock)>,
    pub left: Vec<K>,
    /// The tracks after the change, which [`GridTracks::line`] numbers; how long they come to be
    /// is the layout's to say.
    pub tracks: GridTracks,
}

impl GridTracks {
    /// Its columns (`axis` across) or its rows (down), each as its start and its end.
    #[must_use]
    pub fn along(&self, axis: Axis) -> &[(i64, i64)] {
        axis.of((&self.columns[..], &self.rows[..]))
    }

    /// How long each of them is written to be.
    #[must_use]
    pub fn sizes_along(&self, axis: Axis) -> &[TrackSize] {
        axis.of((&self.sizes.0[..], &self.sizes.1[..]))
    }

    /// Whether the list of its columns or of its rows can be written again: one with line names,
    /// areas, bounds or a repetition as often as fits is the source's to change.
    #[must_use]
    pub fn listed(&self, axis: Axis) -> bool {
        axis.of(self.listed)
    }

    /// Whether the container states its `at`th column or row; its items made any other, which is
    /// gone without them.
    #[must_use]
    pub fn is_stated(&self, axis: Axis, at: usize) -> bool {
        self.stated_along(axis).contains(&at)
    }

    fn stated_along(&self, axis: Axis) -> Range<usize> {
        axis.of((self.stated.0.clone(), self.stated.1.clone()))
    }

    /// The list that states the tracks it states now and those up to the `until`th, which its
    /// items made; none for a list only the source changes, and where `from` stands before the
    /// first track a list can state.
    fn list(&self, axis: Axis, from: usize, until: usize) -> Option<Vec<TrackSize>> {
        let stated = self.stated_along(axis);
        let list = self
            .sizes_along(axis)
            .get(stated.start..until.max(stated.end))?;
        let writes = self.listed(axis) && from >= stated.start;
        (writes && !list.contains(&TrackSize::Bounded)).then(|| list.to_vec())
    }

    /// The list with the `border`th track `first` EMU long and the next one taking the rest of
    /// what the two cover, so that no other track changes. Two shares divide the parts they
    /// have together; a track as long as what it holds gets a length.
    #[must_use]
    pub fn resized(&self, axis: Axis, border: usize, first: i64) -> Option<Vec<TrackSize>> {
        let mut list = self.list(axis, border, border + 2)?;
        let [a, b] = *self.along(axis).get(border..border + 2)? else {
            return None;
        };
        let (long, next) = (a.1 - a.0, b.1 - b.0);
        let first = held(first, long + next);
        let at = border - self.stated_along(axis).start;
        let shares = |t: &TrackSize| matches!(t, TrackSize::Share { .. });
        match (list[at], list[at + 1]) {
            (
                TrackSize::Share { parts, narrows },
                TrackSize::Share {
                    parts: other,
                    narrows: too,
                },
            ) => {
                let sum = parts + other;
                let share = sum as f64 * first as f64 / (long + next).max(1) as f64;
                let parts = stepped(whole(share)).min(sum - SHARE_STEP).max(1);
                list[at] = TrackSize::Share { parts, narrows };
                list[at + 1] = TrackSize::Share {
                    parts: (sum - parts).max(1),
                    narrows: too,
                };
            }
            (one, two) => {
                let divide = list.iter().filter(|t| shares(t)).count() > 1;
                list[at] = one.at(long, first, divide);
                list[at + 1] = two.at(next, long + next - first, divide);
            }
        }
        Some(list)
    }

    /// How long the `border`th track can be made against the next one, in EMU; none where the
    /// border between them is not one to move.
    #[must_use]
    pub fn reach(&self, axis: Axis, border: usize) -> Option<(i64, i64)> {
        self.list(axis, border, border + 2)?;
        let [a, b] = *self.along(axis).get(border..border + 2)? else {
            return None;
        };
        let both = a.1 - a.0 + b.1 - b.0;
        Some((held(0, both), held(both, both)))
    }

    /// Whether a track can be added before its `at`th, as long as its `like`th is written to be
    /// ([`Laid::track_added`]).
    #[must_use]
    pub fn adds(&self, axis: Axis, at: usize, like: usize) -> bool {
        let size = self.sizes_along(axis).get(like);
        size.is_some_and(|size| *size != TrackSize::Bounded) && self.list(axis, at, at).is_some()
    }

    /// The list with every track one equal share.
    #[must_use]
    pub fn evened(&self, axis: Axis) -> Option<Vec<TrackSize>> {
        let count = self.along(axis).len();
        self.list(axis, self.stated_along(axis).start, count)
            .map(|list| vec![TrackSize::ONE; list.len()])
    }

    /// Itself with a track more before the `at`th along `axis`, or with that track taken away.
    fn counted(&self, axis: Axis, at: usize, more: bool) -> Self {
        let mut to = self.clone();
        let (extents, sizes, stated) = match axis {
            Axis::Row => (&mut to.columns, &mut to.sizes.0, &mut to.stated.0),
            Axis::Column => (&mut to.rows, &mut to.sizes.1, &mut to.stated.1),
        };
        if more {
            let start = extents.get(at).or(extents.last()).map_or(0, |t| t.0);
            extents.insert(at.min(extents.len()), (start, start));
            sizes.insert(at.min(sizes.len()), TrackSize::Content);
            stated.end = stated.end.max(at) + 1;
        } else {
            extents.remove(at);
            sizes.remove(at);
            if at < stated.start {
                stated.start -= 1;
                stated.end -= 1;
            } else if at < stated.end {
                stated.end -= 1;
            }
        }
        to
    }
}

/// `first` with [`SHORTEST`] left on either side of the border within `both`, or the middle of
/// two tracks too short for that.
fn held(first: i64, both: i64) -> i64 {
    match both < 2 * SHORTEST {
        true => both / 2,
        false => first.clamp(SHORTEST, both - SHORTEST),
    }
}

impl CellBlock {
    /// Its first track along `axis` and how many it covers.
    #[must_use]
    pub fn along(&self, axis: Axis) -> (usize, usize) {
        match axis {
            Axis::Row => (self.column, self.columns),
            Axis::Column => (self.row, self.rows),
        }
    }

    /// Itself from the track `start` on over `span` of them along `axis`.
    fn over(self, axis: Axis, start: usize, span: usize) -> Self {
        match axis {
            Axis::Row => CellBlock {
                column: start,
                columns: span,
                ..self
            },
            Axis::Column => CellBlock {
                row: start,
                rows: span,
                ..self
            },
        }
    }
}

impl<K: Ord + Clone> Laid<K> {
    /// The cells of the items of `grid`, in the order they are written.
    fn stands(&self, grid: &K) -> Option<Vec<(K, CellBlock)>> {
        let items = &self.nodes.get(grid)?.children;
        let cells = |key: &K| self.nodes.get(key).and_then(|node| node.cells);
        Some(
            items
                .iter()
                .filter_map(|key| Some((key.clone(), CellBlock::from(cells(key)?))))
                .collect(),
        )
    }

    /// What `grid` comes to with a track more before its `at`th along `axis`, as long as its
    /// `like`th is written to be: the items from there on stand one track farther, and one over
    /// the tracks on both sides covers the new one as well. `None` for a list only the source
    /// changes.
    #[must_use]
    pub fn track_added(
        &self,
        grid: &K,
        axis: Axis,
        at: usize,
        like: usize,
    ) -> Option<TracksChanged<K>> {
        let tracks = self.grids.get(grid)?;
        let mut list = tracks
            .list(axis, at, at)
            .filter(|_| tracks.adds(axis, at, like))?;
        let size = *tracks.sizes_along(axis).get(like)?;
        list.insert(at - tracks.stated_along(axis).start, size);
        let stands = self.stands(grid)?.into_iter().map(|(key, block)| {
            let (start, span) = block.along(axis);
            let to = match (start >= at, start + span > at) {
                (true, _) => block.over(axis, start + 1, span),
                (false, true) => block.over(axis, start, span + 1),
                (false, false) => block,
            };
            (key, to)
        });
        Some(TracksChanged {
            list: Some(list),
            stands: stands.collect(),
            left: Vec::new(),
            tracks: tracks.counted(axis, at, true),
        })
    }

    /// What `grid` comes to without its `at`th track along `axis`: the items past it stand one
    /// track nearer, and one over it and others covers one track less. `None` for its only
    /// track and for a list only the source changes.
    #[must_use]
    pub fn track_removed(&self, grid: &K, axis: Axis, at: usize) -> Option<TracksChanged<K>> {
        let tracks = self.grids.get(grid)?;
        let count = tracks.along(axis).len();
        if at >= count || count == 1 {
            return None;
        }
        let stated = tracks.stated_along(axis);
        let list = match tracks.is_stated(axis, at) {
            true => {
                let mut list = tracks.list(axis, at, at)?;
                list.remove(at - stated.start);
                Some(list)
            }
            false => None,
        };
        let mut stands = Vec::new();
        let mut left = Vec::new();
        for (key, block) in self.stands(grid)? {
            let (start, span) = block.along(axis);
            match () {
                () if start > at => stands.push((key, block.over(axis, start - 1, span))),
                () if start + span <= at => stands.push((key, block)),
                () if span > 1 => stands.push((key, block.over(axis, start, span - 1))),
                () => left.push(key),
            }
        }
        Some(TracksChanged {
            list,
            stands,
            left,
            tracks: tracks.counted(axis, at, false),
        })
    }
}

impl<K: Ord + Clone> TracksChanged<K> {
    /// Gives each item left without a cell the next open one in row order, a row more where none
    /// is open.
    pub fn rehome(&mut self) {
        let columns = self.tracks.columns.len().max(1);
        let mut held: BTreeSet<(usize, usize)> = self
            .stands
            .iter()
            .flat_map(|(_, block)| {
                (block.row..block.row + block.rows).flat_map(move |row| {
                    (block.column..block.column + block.columns).map(move |column| (column, row))
                })
            })
            .collect();
        let mut open = (0..).map(|n| (n % columns, n / columns));
        for key in mem::take(&mut self.left) {
            let next = open.by_ref().find(|cell| held.insert(*cell));
            if let Some((column, row)) = next {
                self.stands.push((key, CellBlock::one(column, row)));
            }
        }
    }
}
