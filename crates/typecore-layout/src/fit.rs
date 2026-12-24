//! What the flow of a container makes of a change of one length in it, told while a person drags
//! the length and before anything is laid out again.
//!
//! The answer follows the flow's own rules over the lengths of the last layout: room that is
//! left goes to the items that take shares, or back to those laid out shorter than they state,
//! and room that lacks is given by the items that shrink, each down to the least its contents
//! allow. It is a reading for a line of text; what is laid out after the change is the layout's.

use crate::{Arrangement, Axis, Laid, LaidNode};

/// What becomes of the items of a flow, in whole EMU along the axis asked about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fit {
    /// How much longer the items whose length was not given get together; below 0 for shorter.
    pub others: i64,
    /// The room no item takes.
    pub left: i64,
    /// How far the items reach past the room.
    pub past: i64,
}

impl<K: Ord + Clone> Laid<K> {
    /// What becomes of the other items of its container when the item `item` gets `length` along
    /// `axis`; `None` for an element no flow of one line places and in a container that is as
    /// long along `axis` as what it holds.
    #[must_use]
    pub fn item_fit(&self, item: &K, axis: Axis, length: i64) -> Option<Fit> {
        let node = self.nodes.get(item).filter(|n| n.in_flow)?;
        let container = node.parent.as_ref()?;
        if axis.of(self.nodes.get(container)?.fitted) {
            return None;
        }
        let (from, to) = self.content(container)?.span(axis);
        self.fit(container, axis, to - from, Some((item, length)), &[])
    }

    /// What becomes of the items of `container` when more of the sizes `joined` (across and down)
    /// are put among them, which keep their lengths; `None` for a container of no flow of one
    /// line and for one as long along it as what it holds.
    #[must_use]
    pub fn joined_fit(&self, container: &K, joined: &[(i64, i64)]) -> Option<Fit> {
        let node = self.nodes.get(container)?;
        let Arrangement::Flex { axis, .. } = node.arrangement else {
            return None;
        };
        if axis.of(node.fitted) {
            return None;
        }
        let (from, to) = self.content(container)?.span(axis);
        let lengths: Vec<i64> = joined.iter().map(|size| axis.of(*size)).collect();
        self.fit(container, axis, to - from, None, &lengths)
    }

    /// What becomes of the items of `container` when it gets `length` along its flow; `None` for
    /// a container of no flow of one line.
    #[must_use]
    pub fn container_fit(&self, container: &K, length: i64) -> Option<Fit> {
        let node = self.nodes.get(container)?;
        let Arrangement::Flex { axis, .. } = node.arrangement else {
            return None;
        };
        let room = (length - node.spacing?.padded(axis)).max(0);
        self.fit(container, axis, room, None, &[])
    }

    /// The least length along `axis` the items of a flow leave the node `key` when they need its
    /// room: what the contents of a leaf allow, and what the items of a container do together.
    #[must_use]
    pub fn least(&self, key: &K, axis: Axis) -> i64 {
        let Some(node) = self.nodes.get(key) else {
            return 0;
        };
        // A least a style states takes the place of what the contents allow, as in CSS.
        if let Some(stated) = axis.of(node.limits).least {
            return stated;
        }
        match node.spacing {
            None => node.min_content.map_or(0, |least| axis.of(least)),
            Some(spacing) => {
                spacing.padded(axis) + self.least_of_items(key, node, axis, spacing.along(axis))
            }
        }
    }

    /// The least length along `axis` the items of the container `key`, whose node is `node`, need
    /// inside its padding with `gap` between them.
    fn least_of_items(&self, key: &K, node: &LaidNode<K>, axis: Axis, gap: i64) -> i64 {
        let kept = self.placed_in(node).map(|item| self.kept(item, axis));
        let together = |lengths: Vec<i64>| {
            lengths.iter().sum::<i64>() + gap * lengths.len().saturating_sub(1) as i64
        };
        match (node.arrangement, self.grids.get(key)) {
            (
                Arrangement::Flex {
                    axis: flow,
                    wrap: false,
                    ..
                },
                _,
            ) if flow == axis => together(kept.collect()),
            (Arrangement::Grid { .. }, Some(tracks)) => {
                let tracks = 0..axis.of((tracks.columns.len(), tracks.rows.len()));
                together(
                    tracks
                        .map(|track| self.track_least(node, axis, track))
                        .collect(),
                )
            }
            _ => kept.max().unwrap_or_default(),
        }
    }

    /// The length along `axis` the item `key` keeps in a container that is as short as it can
    /// be: its own where it gives no room, else the least it has, its margins counted.
    fn kept(&self, key: &K, axis: Axis) -> i64 {
        let Some(node) = self.nodes.get(key) else {
            return 0;
        };
        let stated = axis.of(node.authored).filter(|_| !node.shrinks);
        stated.unwrap_or_else(|| self.least(key, axis)) + axis.of(node.margins)
    }

    /// The least length of the `track`th column or row of the grid `grid`: that of the longest of
    /// the items standing in it alone.
    fn track_least(&self, grid: &LaidNode<K>, axis: Axis, track: usize) -> i64 {
        let alone = |item: &&K| {
            let cells = self.nodes.get(*item).and_then(|n| n.cells);
            cells.is_some_and(|c| {
                axis.of((c.column, c.row)) == track && axis.of((c.columns, c.rows)) == 1
            })
        };
        let items = self.placed_in(grid).filter(alone);
        items
            .map(|item| self.kept(item, axis))
            .max()
            .unwrap_or_default()
    }

    /// What becomes of the items of `container` along `axis` in `room`, the item of `given` as
    /// long as it says and items of the lengths `joined` among them.
    fn fit(
        &self,
        container: &K,
        axis: Axis,
        room: i64,
        given: Option<(&K, i64)>,
        joined: &[i64],
    ) -> Option<Fit> {
        let node = self.nodes.get(container)?;
        let Arrangement::Flex {
            axis: flow,
            wrap: false,
            ..
        } = node.arrangement
        else {
            return None;
        };
        let set = |key: &K| given.filter(|(item, _)| *item == key).map(|(_, to)| to);
        if flow != axis {
            let (item, length) = given?;
            let past = length + axis.of(self.nodes.get(item)?.margins) - room;
            return Some(Fit {
                past: past.max(0),
                ..Fit::default()
            });
        }
        let items = self.placed_in(node);
        let gaps = (items.clone().count() + joined.len()).saturating_sub(1) as i64;
        let mut free = room - node.spacing?.along(axis) * gaps - joined.iter().sum::<i64>();
        let (mut gives, mut lacks, mut shares) = (0, 0, false);
        for key in items {
            let item = self.nodes.get(key)?;
            free -= axis.of(item.margins);
            if let Some(length) = set(key) {
                free -= length;
                continue;
            }
            let (from, to) = self.frames.get(key)?.span(axis);
            let laid = to - from;
            free -= laid;
            shares |= item.grows;
            if item.shrinks || item.grows {
                gives += (laid - self.least(key, axis)).max(0);
            }
            lacks += (axis.of(item.authored).unwrap_or(laid) - laid).max(0);
        }
        let others = match (free >= 0, shares) {
            (true, true) => free,
            (true, false) => free.min(lacks),
            (false, _) => -gives.min(-free),
        };
        let rest = free - others;
        Some(Fit {
            others,
            left: rest.max(0),
            past: (-rest).max(0),
        })
    }
}
