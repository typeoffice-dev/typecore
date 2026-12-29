//! What an edit of words that is refused leaves: the edits asked for after it, the caret and the
//! selection as they would stand had it never been asked for. What was selected before it is
//! selected again, and an edit typed after it is typed over that.

use typecore_text::editing::{TextPos, TextSpan};

use super::Unsettled;
use super::words::after;

/// What is selected in words: the caret and the selection's other end, the caret's own place for
/// nothing selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Selected {
    pub(super) caret: TextPos,
    pub(super) anchor: TextPos,
}

impl Selected {
    pub(super) fn span(self) -> TextSpan {
        TextSpan::between(self.anchor, self.caret)
    }

    fn is_caret(self) -> bool {
        key(self.caret) == key(self.anchor)
    }
}

/// An edit of words asked for and not settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Waiting {
    pub(super) edit: Unsettled,
    /// What was selected in the words when it was asked for; none where the words were left in
    /// the same event.
    pub(super) before: Option<Selected>,
}

/// An edit made after the one taken back.
#[derive(Debug)]
struct Later {
    /// What it replaces in the words that hold the edit taken back, and in the words without it.
    was: TextSpan,
    is: TextSpan,
    text: String,
}

impl Later {
    /// Where a place in the text it wrote, or at either end of that text, stands without the edit
    /// taken back; none for any other place.
    fn written(&self, pos: TextPos) -> Option<TextPos> {
        let (was, is) = (self.was.start, self.is.start);
        let end = after(was, &self.text);
        (key(was) <= key(pos) && key(pos) <= key(end)).then(|| shifted(pos, was, is))
    }
}

/// An edit of words taken back out of the edits made after it.
///
/// A place is read back through the edits after it, last to first, until it lies in the text one
/// of them wrote or stands in the words that hold the edit taken back alone, and from there
/// through the same edits as they are made without it.
#[derive(Debug)]
pub(super) struct TakenBack<'a> {
    edit: &'a Waiting,
    later: Vec<Later>,
}

impl<'a> TakenBack<'a> {
    pub(super) fn new(edit: &'a Waiting) -> Self {
        TakenBack {
            edit,
            later: Vec::new(),
        }
    }

    /// Puts `next`, the edit asked for next in the same words, where it stands without the one
    /// taken back: one that replaced what was selected replaces what is selected now.
    pub(super) fn put_back(&mut self, next: &mut Waiting) {
        let was = next.edit.range;
        let over_selection = next.before.is_some_and(|before| before.span() == was);
        next.before = next.before.map(|before| self.selected(before));
        next.edit.range = match next.before {
            Some(now) if over_selection => now.span(),
            _ => TextSpan::between(self.place(was.start, None), self.place(was.end, None)),
        };
        self.later.push(Later {
            was,
            is: next.edit.range,
            text: next.edit.text.clone(),
        });
    }

    /// What is selected without the edit where `now` is with it: what was selected before it
    /// where the caret still stands as the edit left it.
    pub(super) fn selected(&self, now: Selected) -> Selected {
        let before = self.edit.before.filter(|_| now.is_caret());
        Selected {
            caret: self.place(now.caret, before.map(|b| b.caret)),
            anchor: self.place(now.anchor, before.map(|b| b.anchor)),
        }
    }

    /// Where `pos` stands without the edit; `left` for the place the edit left the caret at, the
    /// end of what it replaced for none.
    fn place(&self, pos: TextPos, left: Option<TextPos>) -> TextPos {
        let mut pos = pos;
        for (i, later) in self.later.iter().enumerate().rev() {
            if let Some(at) = later.written(pos) {
                return self.carried(at, i + 1);
            }
            pos = over(pos, written(later.was.start, &later.text), later.was.end);
        }
        let Unsettled { range, text, .. } = &self.edit.edit;
        let wrote = written(range.start, text);
        let at = match left {
            Some(left) if key(pos) == key(wrote.end) => left,
            _ => over(pos, wrote, range.end),
        };
        self.carried(at, 0)
    }

    /// `pos` carried over the later edits from the `from`-th on, as they are made without the
    /// edit taken back.
    fn carried(&self, pos: TextPos, from: usize) -> TextPos {
        self.later[from..].iter().fold(pos, |pos, later| {
            over(pos, later.is, after(later.is.start, &later.text))
        })
    }
}

fn key(pos: TextPos) -> (usize, usize) {
    (pos.paragraph, pos.offset)
}

/// The characters `text` takes once it is written at `start`.
fn written(start: TextPos, text: &str) -> TextSpan {
    TextSpan {
        start,
        end: after(start, text),
    }
}

/// `pos` as far after `to` as it stands after `from`.
fn shifted(pos: TextPos, from: TextPos, to: TextPos) -> TextPos {
    match pos.paragraph == from.paragraph {
        true => TextPos::new(to.paragraph, to.offset + pos.offset - from.offset),
        false => TextPos::new(to.paragraph + pos.paragraph - from.paragraph, pos.offset),
    }
}

/// `pos` once what `span` holds gives way to characters that end at `end`: a place before the
/// span stays, one inside it goes to its start, one after it keeps its distance to its end.
fn over(pos: TextPos, span: TextSpan, end: TextPos) -> TextPos {
    if key(pos) <= key(span.start) {
        pos
    } else if key(pos) < key(span.end) {
        TextPos::new(span.start.paragraph, span.start.offset)
    } else {
        shifted(pos, span.end, end)
    }
}

#[cfg(test)]
mod tests;
