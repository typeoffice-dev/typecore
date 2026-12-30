//! The names of the outer levels of an axis of several, each set in the slots of its group.

use super::{NameRoom, Names, Setter, lines_in};
use crate::chart::common::axis::names::AxisText;
use crate::chart::common::breaks::NameLine;
use crate::chart::context::Chart;

/// The names of one outer level of an axis as they are set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LevelNames {
    /// The lines of the name of each group.
    pub lines: Vec<Vec<NameLine>>,
    /// How far the names reach away from the axis from where their boxes start, px.
    pub extent: f64,
}

/// One group of an outer level: how many slots it spans, and its name.
pub(crate) type Group<'n> = (usize, &'n str);

impl Names {
    /// These names, set in `room`, with those of the outer `levels` of their axis, up the side of a plot
    /// (`beside`) or along it.
    ///
    /// Each name stands in the slots of its group, broken between words and within a word that is wider. PowerPoint
    /// 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `tiers`: "Accessories and all the rest" of 18 pt,
    /// 197.98 pt long, stayed on one line in 198.52 pt, and beside bars, where the names read upward, one was cut
    /// after six lines, as many as half of the 290 pt between the insets of its chart holds. Along the foot and the
    /// top they are as many as half of the height holds.
    pub(crate) fn with_levels(
        self,
        chart: &Chart<'_, '_>,
        text: &AxisText,
        levels: &[Vec<Group<'_>>],
        (room, beside): (&NameRoom, bool),
    ) -> Self {
        let setter = Setter {
            chart,
            text,
            names: &[],
        };
        let slot = room.slot(self.ends);
        let across = if beside {
            room.across + text.side_cut()
        } else {
            room.across - text.box_gap()
        };
        let most = lines_in(across, text.line());
        let set = |(slots, name): &Group<'_>| setter.block(name, *slots as f64 * slot, most);
        let high = |lines: &Vec<NameLine>| {
            if beside {
                text.group_lines(chart, lines).0
            } else {
                text.height_of(chart, lines)
            }
        };
        let level = |groups: &Vec<Group<'_>>| {
            let lines: Vec<Vec<NameLine>> = groups.iter().map(set).collect();
            LevelNames {
                extent: lines.iter().map(high).fold(text.line(), f64::max),
                lines,
            }
        };
        Self {
            levels: levels.iter().map(level).collect(),
            ..self
        }
    }
}
