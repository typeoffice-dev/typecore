//! What a style says decides the length of a box along an axis, which an editor names the way a
//! layout or an item is sized by and judges a change of one length by.

use taffy::{
    AlignItems, AlignItemsKeyword, Display, ExpandedDimension, ExpandedLengthPercentageAuto,
    FlexDirection, LengthPercentageAuto, Style,
};

use crate::Axis;

/// How a container decides the lengths of its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// One after the other along an axis, sharing the room there is.
    Along(Axis),
    /// Each in its cell.
    Cells,
    /// One under the next, each as wide as the container.
    Block,
}

impl Flow {
    /// The flow of a container of `style`.
    #[must_use]
    pub fn of(style: &Style) -> Self {
        match style.display {
            Display::Flex => match style.flex_direction {
                FlexDirection::Row | FlexDirection::RowReverse => Flow::Along(Axis::Row),
                FlexDirection::Column | FlexDirection::ColumnReverse => Flow::Along(Axis::Column),
            },
            Display::Grid => Flow::Cells,
            Display::Block | Display::FlowRoot | Display::None => Flow::Block,
        }
    }

    /// The name it is written down by outside a source.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Flow::Along(Axis::Row) => "row",
            Flow::Along(Axis::Column) => "column",
            Flow::Cells => "grid",
            Flow::Block => "block",
        }
    }

    /// The flow written down as `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let along = [Axis::Row, Axis::Column].map(Flow::Along);
        let mut flows = along.into_iter().chain([Flow::Cells, Flow::Block]);
        flows.find(|flow| flow.name() == name)
    }
}

/// What decides the length of a box along an axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sizing {
    /// A length it states, EMU.
    Stated(f64),
    /// What it holds.
    Content,
    /// A share of the room the other items of its flow leave.
    Share,
    /// The line or the cell it stands in.
    Stretch,
    /// The room between the two insets it states.
    Between,
    /// A percentage or a sizing keyword other than these.
    Other,
}

/// What of a style says a [`Sizing`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaidBy {
    Grow,
    Basis,
    Size,
    Alignment,
    Insets,
}

impl Sizing {
    /// What decides the length along `axis` of an item of `style` in a container of the style
    /// `holder`, and what of the two says so.
    #[must_use]
    pub fn of_item(style: &Style, holder: &Style, axis: Axis) -> (Self, SaidBy) {
        if Flow::of(holder) == Flow::Along(axis) {
            if style.flex_grow > 0.0 {
                return (Sizing::Share, SaidBy::Grow);
            }
            let basis = match style.flex_basis.expand() {
                ExpandedDimension::Auto => None,
                ExpandedDimension::Length(l) => Some(Sizing::Stated(f64::from(l))),
                ExpandedDimension::Content => Some(Sizing::Content),
                _ => Some(Sizing::Other),
            };
            if let Some(sizing) = basis {
                return (sizing, SaidBy::Basis);
            }
        }
        match own(style, axis) {
            ExpandedDimension::Length(l) => (Sizing::Stated(f64::from(l)), SaidBy::Size),
            ExpandedDimension::Auto => match stretches(style, holder, axis) {
                true => (Sizing::Stretch, SaidBy::Alignment),
                false => (Sizing::Content, SaidBy::Size),
            },
            ExpandedDimension::Stretch => (Sizing::Stretch, SaidBy::Size),
            ExpandedDimension::Content => (Sizing::Content, SaidBy::Size),
            _ => (Sizing::Other, SaidBy::Size),
        }
    }

    /// What decides the length along `axis` of a box of `style` placed by its insets, and what of
    /// its style says so.
    #[must_use]
    pub fn of_placed(style: &Style, axis: Axis) -> (Self, SaidBy) {
        let inset = &style.inset;
        let held = match axis {
            Axis::Row => [inset.left, inset.right],
            Axis::Column => [inset.top, inset.bottom],
        };
        let held = held.into_iter().all(is_stated);
        match own(style, axis) {
            ExpandedDimension::Length(l) => (Sizing::Stated(f64::from(l)), SaidBy::Size),
            ExpandedDimension::Auto | ExpandedDimension::Stretch if held => {
                (Sizing::Between, SaidBy::Insets)
            }
            ExpandedDimension::Auto | ExpandedDimension::Content => (Sizing::Content, SaidBy::Size),
            _ => (Sizing::Other, SaidBy::Size),
        }
    }
}

/// The length `style` states along `axis`.
fn own(style: &Style, axis: Axis) -> ExpandedDimension {
    match axis {
        Axis::Row => style.size.width,
        Axis::Column => style.size.height,
    }
    .expand()
}

fn is_stated(v: LengthPercentageAuto) -> bool {
    !matches!(v.expand(), ExpandedLengthPercentageAuto::Auto)
}

/// Whether an item of `style` that states no length along `axis` is as long as the line or the
/// cell of its container of the style `holder`: across the flow of a row or a column and in the
/// cells of a grid, unless it is aligned otherwise.
#[must_use]
pub fn stretches(style: &Style, holder: &Style, axis: Axis) -> bool {
    let aligned = |own: Option<AlignItems>, all: AlignItems| {
        matches!(
            own.unwrap_or(all).keyword,
            AlignItemsKeyword::Normal | AlignItemsKeyword::Stretch
        )
    };
    match (Flow::of(holder), axis) {
        (Flow::Along(along), _) if along == axis => false,
        (Flow::Along(_), _) | (Flow::Cells, Axis::Column) => {
            aligned(style.align_self, holder.align_items)
        }
        (Flow::Cells, Axis::Row) => aligned(style.justify_self, holder.justify_items),
        (Flow::Block, Axis::Row) => true,
        (Flow::Block, Axis::Column) => false,
    }
}

/// Whether a box of `style` is as long along `axis` as what it holds: as an item of a container
/// of the style `holder`, or placed by its insets (none).
#[must_use]
pub fn as_long_as_content(style: &Style, holder: Option<&Style>, axis: Axis) -> bool {
    let (sizing, _) = match holder {
        Some(holder) => Sizing::of_item(style, holder, axis),
        None => Sizing::of_placed(style, axis),
    };
    sizing == Sizing::Content
}
