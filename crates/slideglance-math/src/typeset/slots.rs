//! Which `mathbackground` fill the layout engine returned belongs to what.
//!
//! The layout engine reports a background as a rectangle and a colour and
//! nothing else, so a box this crate places itself (a matrix, a display
//! n-ary operator) is handed to
//! the engine as an `<mspace>` with a background, and the colour is the
//! only thing that can say which box a fill stands for. A colour chosen
//! from a range the document does not use would still be a colour the
//! document could use. So before the markup reaches the engine every
//! `mathbackground` in it, the document's own included, is rewritten to a
//! slot number spelled as a colour, and a side table says what each slot
//! is: a placed box, or the document's fill with the colour it asked for.
//! Every fill the engine returns is then one this module numbered, and a
//! document colour cannot be mistaken for a placed box because no
//! document colour reaches the engine at all.

use formulary::{Color, Item, LayoutOptions, layout, parse};

use super::MathFace;

/// What a slot number stands for.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Slot {
    /// The box of the placed part (a matrix, a display n-ary operator)
    /// with this index.
    Part(usize),
    /// A fill the document asked for: the colour the engine reads its
    /// value as, or `None` where the value is not one it paints, in which
    /// case nothing is drawn, as the engine would draw nothing.
    Document(Option<Color>),
}

/// The slot table of one piece of markup.
#[derive(Debug, Default)]
pub(super) struct Slots {
    slots: Vec<Slot>,
}

/// The most slots a colour can number: 24 bits of red, green and blue.
const MAX_SLOTS: usize = 1 << 24;

impl Slots {
    /// Add `slot` and return the attribute value that names it, or `None`
    /// when the table is full.
    pub(super) fn push(&mut self, slot: Slot) -> Option<String> {
        let index = self.slots.len();
        if index >= MAX_SLOTS {
            return None;
        }
        self.slots.push(slot);
        // Alpha zero: were a slot ever painted as it stands, it would
        // paint nothing.
        Some(format!("#{index:06X}00"))
    }

    /// Record a fill the document asked for with `value` and return the
    /// attribute value that names its slot.
    pub(super) fn document(&mut self, value: &str, face: &MathFace) -> Option<String> {
        self.push(Slot::Document(engine_color(value, face)))
    }

    /// The slot a fill of `color` returned by the engine names.
    pub(super) fn get(&self, color: Color) -> Option<&Slot> {
        let index = usize::from(color.r) << 16 | usize::from(color.g) << 8 | usize::from(color.b);
        if color.a != 0 {
            return None;
        }
        self.slots.get(index)
    }
}

/// The colour the engine paints for a `mathbackground` of `value`, read
/// back from the engine itself so that what counts as a colour is its
/// decision and not a second statement of it here.
fn engine_color(value: &str, face: &MathFace) -> Option<Color> {
    let markup = format!(
        "<math><mspace width=\"1em\" height=\"1em\" mathbackground=\"{}\"/></math>",
        escape(value)
    );
    let root = parse(&markup).ok()?;
    let laid_out = layout(&root, face.layout(), &LayoutOptions::new(1.0));
    laid_out.items.iter().find_map(|item| match item {
        Item::Background { color, .. } => Some(*color),
        _ => None,
    })
}

/// `value` escaped for a double-quoted attribute.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::MathFontSource;

    #[test]
    fn a_slot_is_read_back_as_itself_and_nothing_else_is() {
        let mut slots = Slots::default();
        for i in 0..300 {
            slots.push(Slot::Part(i));
        }
        let c = |r, g, b, a| Color { r, g, b, a };
        assert_eq!(slots.get(c(0, 1, 2, 0)), Some(&Slot::Part(258)));
        assert_eq!(slots.get(c(0, 1, 44, 0)), None);
        assert_eq!(slots.get(c(0, 0, 1, 255)), None);
    }

    #[test]
    fn a_document_colour_is_the_one_the_engine_reads() {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        let mut slots = Slots::default();
        slots.document("#5A000000", &face);
        slots.document("not a colour", &face);
        slots.document("red", &face);
        let c = |r, g, b, a| Color { r, g, b, a };
        assert_eq!(
            slots.get(c(0, 0, 0, 0)),
            Some(&Slot::Document(Some(c(0x5A, 0, 0, 0))))
        );
        assert_eq!(slots.get(c(0, 0, 1, 0)), Some(&Slot::Document(None)));
        assert_eq!(
            slots.get(c(0, 0, 2, 0)),
            Some(&Slot::Document(Some(c(255, 0, 0, 255))))
        );
    }
}
