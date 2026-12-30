//! The room the names of an axis are set in.

/// How far from the edge of the room of the chart its plot stands where nothing else takes room,
/// px.
pub(crate) const END_MARGIN: f64 = 8.0;

/// The room an axis's names are set in, px.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NameRoom {
    /// The length along the axis of what the chart's title and its legend leave, or of the plot
    /// itself where a manual layout states it (`fixed`).
    pub along: f64,
    /// What the other parts of the chart take of it at the axis's left end and its right end.
    pub taken: (f64, f64),
    /// The most the names may reach away from the axis, the gap between them included.
    pub across: f64,
    /// The slots the axis is divided into.
    pub slots: usize,
    /// How many of them a name has to stand in: those of a step of a date axis, else one.
    pub named: f64,
    /// The names stand on the ends of the slots, not in their middles.
    pub on_ticks: bool,
    /// The axis runs from the right.
    pub reversed: bool,
    /// The plot keeps its length whatever the names at its ends reach.
    pub fixed: bool,
    /// Names that do not fit may lean. Those of an axis of several levels stand upright
    /// (`grouped` slides 3, 5 and 6).
    pub leans: bool,
}

impl NameRoom {
    /// The length of the axis before the names at its ends take any.
    pub(super) fn along_whole(&self) -> f64 {
        (self.along - self.taken.0 - self.taken.1).max(0.0)
    }

    /// What each of the names has of the axis, those that stand on its ticks as well: they are one
    /// more than the slots (`low` slide 59).
    pub(super) fn share(&self) -> f64 {
        let names = self.slots + usize::from(self.on_ticks);
        self.along_whole() / names.max(1) as f64
    }

    /// The width of a slot between the ends `ends` of the plot.
    pub(super) fn slot(&self, ends: (f64, f64)) -> f64 {
        (self.along - ends.0 - ends.1).max(0.0) / self.slots.max(1) as f64
    }

    /// Where the plot starts and ends, from each end of the room, beside names that reach
    /// `reach` beyond the middles of the first and the last slot.
    ///
    /// The slot is reckoned as if the axis ran through the whole room; where turned names run from
    /// the right, it is added in place of being taken off (`region` slides 28 and 29). Dates that stand level
    /// have the slots of a step: the plot took no room for one that reached past it, up to 0.91 pt from the
    /// frame's edge (`testing/powerpoint-probes/side-legend` slide 583, `chart-drawing`, `dates` slide 53).
    pub(super) fn ends(&self, reach: (f64, f64), turned: bool) -> (f64, f64) {
        if self.fixed {
            return self.taken;
        }
        let half = if self.on_ticks {
            0.0
        } else {
            self.named * self.along / (2.0 * self.slots.max(1) as f64)
        };
        let half = if self.reversed && turned { -half } else { half };
        let end = |taken: f64, reach: f64| {
            if reach > 0.0 {
                taken.max(END_MARGIN + reach - half)
            } else {
                taken
            }
        };
        (end(self.taken.0, reach.0), end(self.taken.1, reach.1))
    }
}
