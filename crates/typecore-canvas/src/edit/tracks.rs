//! The border between two columns or two rows of a grid while a person drags it (layout-ui.md
//! 「격자 트랙 크기와 추가 · 삭제」): the two change and no other. Two shares stop at a simple ratio
//! near one, a length where every dragged length stops ([`super::measure`]).

use typecore_draw::NodeKey;
use typecore_layout::{Axis, TrackSize};

use super::{Drag, EditState, Intent};
use crate::hit::Answers;

/// The ratios two shares stop at.
const RATIOS: [(u8, u8); 5] = [(1, 1), (2, 1), (1, 2), (3, 2), (2, 3)];
/// How near one of them, in screen points, a border stops at it.
const RATIO_REACH: f64 = 6.0;

/// The two columns or rows a drag of the border between them would leave a grid.
#[derive(Clone, Debug, PartialEq)]
pub struct NewTracks {
    pub layout: NodeKey,
    pub axis: Axis,
    /// The first of the two, counted from zero.
    pub border: usize,
    /// How long the two would be, page px, and what they would be written as.
    pub first: f64,
    pub second: f64,
    pub sizes: [TrackSize; 2],
    /// The simple ratio the two stopped at.
    pub ratio: Option<(u8, u8)>,
    /// Whether they are written as anything else than now.
    pub changes: bool,
}

/// A change of the columns or the rows of a grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackChange {
    /// The `border`th of them is `first` page px long and the next one takes the rest of what the
    /// two cover.
    Border { border: usize, first: f64 },
    /// One more before the `at`th, as long as the `like`th is written to be.
    Add { at: usize, like: usize },
}

impl NewTracks {
    /// What a release asks for: nothing where the two stay as they are.
    pub(crate) fn asked(self) -> Option<Intent> {
        self.changes.then_some(Intent::Tracks {
            layout: self.layout,
            axis: self.axis,
            change: TrackChange::Border {
                border: self.border,
                first: self.first,
            },
        })
    }
}

impl EditState {
    /// A press on the border after the `border`th column (`axis` across) or row (down) of the
    /// grid `layout`, the one selected: a drag makes the two beside it longer and shorter.
    pub fn press_border(&mut self, layout: NodeKey, axis: Axis, border: usize, at: (f64, f64)) {
        self.drag = Some(Drag::Border {
            layout,
            axis,
            border,
            from: at,
        });
    }

    /// What a drag of the border from `from` to `at` would leave, `scale` screen points a page
    /// px, a length on whole `steps` (⇧).
    pub(super) fn new_tracks(
        &self,
        slide: &dyn Answers,
        (key, axis, border): (&NodeKey, Axis, usize),
        from: (f64, f64),
        at: (f64, f64),
        (scale, steps): (f64, bool),
    ) -> Option<NewTracks> {
        let layout = slide.layout()?;
        let tracks = layout.tracks(key, axis);
        let [one, two] = *tracks.get(border..border + 2)? else {
            return None;
        };
        let both = one.to - one.from + two.to - two.from;
        let to = one.to - one.from + axis.of(at) - axis.of(from);
        let shared = |size| matches!(size, TrackSize::Share { .. });
        if shared(one.size) && shared(two.size) {
            let stop = |(a, b): (u8, u8)| both * f64::from(a) / f64::from(a + b);
            let near = |ratio: &(u8, u8)| (stop(*ratio) - to).abs() * scale;
            let ratio = RATIOS
                .into_iter()
                .min_by(|a, b| near(a).total_cmp(&near(b)))
                .filter(|ratio| near(ratio) <= RATIO_REACH);
            let mut new = layout.border_to(key, axis, border, ratio.map_or(to, stop))?;
            new.ratio = ratio;
            return Some(new);
        }
        // The length written is the one that stops: the second's where only it is one.
        let first = match shared(one.size) {
            true => both - self.measured(both - to, steps),
            false => self.measured(to, steps),
        };
        layout.border_to(key, axis, border, first)
    }

    /// The two tracks beside a border made one length: a double press on it.
    pub(crate) fn evened(
        slide: &dyn Answers,
        key: &NodeKey,
        axis: Axis,
        border: usize,
    ) -> Option<Intent> {
        let layout = slide.layout()?;
        let tracks = layout.tracks(key, axis);
        let pair = tracks.get(border..border + 2)?;
        let both: f64 = pair.iter().map(|track| track.to - track.from).sum();
        layout.border_to(key, axis, border, both / 2.0)?.asked()
    }
}
