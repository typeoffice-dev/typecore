//! The lines an alignment fills their column with (`<a:pPr @algn>` `just`, `justLow`, `dist` and
//! `thaiDist`): which lines they are, the room each has, and its runs placed again with their
//! shares of it ([`super::spread`]). The line is broken as every other is, and its characters'
//! boxes are read off the pieces placed here, so a caret, a selection and a hit test stand where
//! the letters do.
//!
//! Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/justified-text`):
//!
//! - Every line but the paragraph's last fills its column, one a line break ends among them, and
//!   under `dist` the last too. A box that does not wrap (`wrap="none"`) fills none.
//! - The room is the column's less the first line's indent and all that is on the line. After a
//!   tab only what stands behind the last one is spread.
//! - A mark hanging past the column ([`EastAsianBreaking::hangs`]) hangs there still: what
//!   stands before it fills the column.
//! - A line nothing of which opens (one word under `just`, one letter under `dist`) starts where
//!   it does under `l`, or stands in the middle of its column where a line break or the
//!   paragraph's end closes it. One with a tab stays as it is.

use typecore_font::ADVANCE_GRID_PX;
use typecore_font::kinsoku::{EastAsianBreaking, east_asian_language};
use typecore_font::text_model::ParagraphAlignment;

use super::paragraph::{Item, ParagraphPass};
use super::spread::{Cluster, spread};
use crate::text_block::LineEnding;
use crate::text_wrap::{hangs_marks, line_room};

/// What filling its column did to a line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Filled {
    /// How far past the start of its column it starts, px: half its room for a line standing in
    /// the middle.
    pub inwards: f64,
    /// How much further its characters reach than they advance, px.
    pub spread: f64,
}

impl ParagraphPass<'_> {
    /// Fills the column with the line of `items` that `ending` ends, where the paragraph's
    /// alignment does: its runs are placed again, each with its share of the line's room.
    pub(super) fn fill(
        &self,
        items: &mut [(Item<'_>, &str)],
        ending: LineEnding,
        first_line: bool,
    ) -> Filled {
        let unfilled = Filled::default();
        let Some(alignment) = self.placement.spread else {
            return unfilled;
        };
        let last = ending == LineEnding::Paragraph && alignment != ParagraphAlignment::Dist;
        if last || self.ctx.stacked || !self.ctx.layout.should_wrap {
            return unfilled;
        }
        let indent = if first_line {
            self.first_line_offset
        } else {
            0.0
        };
        let held: f64 = items.iter().map(|(item, _)| item.advance()).sum();
        let room = line_room(self.column.width() - indent) - held;
        let behind_tab = items
            .iter()
            .rposition(|(item, _)| matches!(item, Item::Tab { .. }))
            .map_or(0, |tab| tab + 1);
        let mut runs: Vec<_> = items[behind_tab..]
            .iter_mut()
            .filter_map(|(item, _)| match item {
                Item::Run(run) => Some(run),
                Item::Tab { .. } => None,
            })
            .collect();
        if matches!(
            alignment,
            ParagraphAlignment::JustLow | ParagraphAlignment::ThaiDist
        ) {
            for run in &mut runs {
                run.draw_out(self.ctx.measurer);
            }
        }
        let clusters: Vec<Vec<Cluster>> = runs.iter().map(|run| run.clusters()).collect();
        let hung = match (runs.last(), clusters.last().and_then(|own| own.last())) {
            // A line kept whole ends at most a rounding past its column.
            (Some(run), Some(mark)) if room < -ADVANCE_GRID_PX / 2.0 => {
                let props = run.props;
                let language =
                    east_asian_language(props.lang.as_deref(), props.alt_lang.as_deref());
                let breaking = EastAsianBreaking::of_language(language);
                let hangs = hangs_marks(&self.para.properties)
                    && mark.ch.is_some_and(|ch| breaking.hangs(ch));
                if hangs { mark.width } else { 0.0 }
            }
            _ => 0.0,
        };
        let rtl = self.para.properties.rtl;
        let Some(openings) = spread(alignment, &clusters.concat(), room + hung, rtl) else {
            let closed = ending != LineEnding::Wrap && behind_tab == 0 && room > 0.0;
            return Filled {
                inwards: if closed { room / 2.0 } else { 0.0 },
                ..unfilled
            };
        };
        let mut spread_over = 0.0;
        let mut rest = openings.as_slice();
        for (run, own) in runs.into_iter().zip(&clusters) {
            let (first, others) = rest.split_at(own.len());
            run.widen(first);
            // An equation has no characters a box stands over.
            spread_over += first
                .iter()
                .zip(own)
                .filter(|(_, cluster)| cluster.ch.is_some())
                .map(|(opening, _)| opening.after)
                .sum::<f64>();
            rest = others;
        }
        Filled {
            spread: spread_over,
            ..unfilled
        }
    }
}
