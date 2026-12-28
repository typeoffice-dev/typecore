//! The pieces of one equation that are set on their own.
//!
//! A radical, a delimiter, a matrix cell and a limit are each typeset alone to learn their size
//! before the equation round them is, and so is what stands inside them. A piece inside others is
//! therefore asked for by each of those, and again by every piece they ask for: set anew each time,
//! it would be set more than twice as often for each level it stands deeper. Here each piece is set
//! once and kept by its markup, and what all the pieces of an equation take is bounded.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::{MathFace, Typeset, TypesetOptions, typeset};
use crate::MathError;

/// The most markup the pieces of one equation hold together, a piece asked for again counted
/// again. An equation of a page's length and the pieces it is set by hold some hundred kilobytes.
pub(super) const MARKUP_BYTES: usize = 4 << 20;

/// The most pieces that stand one inside another. Each is set by a call inside that of the piece
/// round it.
pub(super) const MAX_INSIDE: usize = 32;

/// What setting one equation shares among its pieces.
pub(super) struct Pieces<'f, 'a> {
    pub(super) options: TypesetOptions,
    pub(super) face: &'f MathFace<'a>,
    left: Cell<usize>,
    inside: Cell<usize>,
    set: RefCell<HashMap<String, Rc<Typeset>>>,
    outlines: RefCell<HashMap<u16, Option<Arc<str>>>>,
}

impl<'f, 'a> Pieces<'f, 'a> {
    pub(super) fn new(options: TypesetOptions, face: &'f MathFace<'a>) -> Self {
        Self {
            options,
            face,
            left: Cell::new(MARKUP_BYTES),
            inside: Cell::new(0),
            set: RefCell::default(),
            outlines: RefCell::default(),
        }
    }

    /// The whole equation `mathml`, set by its pieces.
    pub(super) fn whole(&self, mathml: &str) -> Result<Typeset, MathError> {
        self.take(mathml)?;
        typeset(mathml, self)
    }

    /// The `<math>` element `mathml` set, once however often it is asked for.
    pub(super) fn set(&self, mathml: String) -> Result<Rc<Typeset>, MathError> {
        self.take(&mathml)?;
        if let Some(known) = self.set.borrow().get(&mathml) {
            return Ok(Rc::clone(known));
        }
        let inside = self.inside.get();
        if inside == MAX_INSIDE {
            return Err(MathError::Unsupported(format!(
                "the equation nests more than {MAX_INSIDE} deep"
            )));
        }
        self.inside.set(inside + 1);
        let set = Rc::new(typeset(&mathml, self)?);
        self.inside.set(inside);
        self.set.borrow_mut().insert(mathml, Rc::clone(&set));
        Ok(set)
    }

    fn take(&self, mathml: &str) -> Result<(), MathError> {
        let left = self.left.get().checked_sub(mathml.len());
        self.left.set(left.ok_or_else(|| {
            MathError::Unsupported(format!(
                "the equation takes more than {MARKUP_BYTES} bytes of markup to set"
            ))
        })?);
        Ok(())
    }

    /// The outline of `glyph` as SVG path data, one text for every place it is drawn at; `None`
    /// for a glyph with none.
    pub(super) fn outline(&self, glyph: u16) -> Option<Arc<str>> {
        self.outlines
            .borrow_mut()
            .entry(glyph)
            .or_insert_with(|| self.face.outline(glyph).map(Arc::from))
            .clone()
    }

    /// The markup left to take, for a test to see what an equation took.
    #[cfg(test)]
    pub(super) fn left(&self) -> usize {
        self.left.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::MathFontSource;

    /// What setting `body` leaves and answers.
    fn set(body: &str) -> (usize, Result<Typeset, MathError>) {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        let pieces = Pieces::new(TypesetOptions::default(), &face);
        let mathml = format!(
            "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\">{body}</math>"
        );
        let set = pieces.whole(&mathml);
        (MARKUP_BYTES - pieces.left(), set)
    }

    fn nested(open: &str, close: &str, levels: usize) -> String {
        format!("{}<mi>x</mi>{}", open.repeat(levels), close.repeat(levels))
    }

    fn fence(c: char) -> String {
        format!("<mo fence=\"true\" stretchy=\"true\">{c}</mo>")
    }

    #[test]
    fn what_stands_inside_others_is_set_once() {
        let (open, close) = (fence('('), fence(')'));
        let delimiter = format!("<mrow class=\"omml-delimiter\">{open}");
        for (open, close) in [
            ("<msqrt>", "</msqrt>"),
            ("<mroot><mrow>", "</mrow><mn>3</mn></mroot>"),
            (&delimiter, &format!("{close}</mrow>")),
        ] {
            let (few, set_few) = set(&nested(open, close, 8));
            let (many, set_many) = set(&nested(open, close, 16));
            assert!(set_few.is_ok() && set_many.is_ok(), "{open}");
            // Twice as deep, each piece is twice as long, there are twice as many of them and
            // each is asked for by twice as many.
            assert!(many < 9 * few, "{open}: {many} bytes against {few}");
        }
    }

    #[test]
    fn an_equation_nested_deeper_than_any_is_refused() {
        let (_, within) = set(&nested("<msqrt>", "</msqrt>", MAX_INSIDE));
        assert!(within.is_ok(), "{within:?}");
        let (_, past) = set(&nested("<msqrt>", "</msqrt>", MAX_INSIDE + 1));
        assert!(matches!(past, Err(MathError::Unsupported(_))), "{past:?}");
    }

    #[test]
    fn an_equation_longer_than_any_is_refused() {
        let (_, past) = set(&"<mi>x</mi>".repeat(MARKUP_BYTES / 10));
        assert!(matches!(past, Err(MathError::Unsupported(_))), "{past:?}");
    }

    #[test]
    fn a_glyph_drawn_many_times_keeps_one_outline() {
        let (_, set) = set("<mn>777</mn>");
        let outlines: Vec<Arc<str>> = set
            .expect("sets")
            .drawables
            .into_iter()
            .filter_map(|d| match d {
                crate::typeset::Drawable::Glyph(g) => Some(g.path_data),
                _ => None,
            })
            .collect();
        assert_eq!(outlines.len(), 3);
        assert!(outlines.iter().all(|o| Arc::ptr_eq(o, &outlines[0])));
    }
}
