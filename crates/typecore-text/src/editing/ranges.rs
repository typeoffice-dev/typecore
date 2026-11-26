//! What a range covers: the boxes a selection is drawn as, a word, a
//! paragraph, the underline of an input method's composition, and the
//! characters around a caret an input method deletes.

use slideglance_draw::Rect;

use super::words::words;
use super::{CompositionMark, EditBody, Quad, SelectionRect, TextPos, TextSpan, point};
use crate::writing::{Axis, Direction};

/// Logically consecutive characters on one line, of one direction, and
/// (for a composition) all in or all out of its active clause.
struct Group {
    line: usize,
    direction: Direction,
    active: bool,
    from: f64,
    to: f64,
}

impl EditBody {
    /// The boxes `range` covers, one a line and a run of one direction,
    /// across its line's strip, in frame px. A character the drawing does
    /// not show adds nothing.
    #[must_use]
    pub fn selection_rects(&self, range: TextSpan) -> Vec<SelectionRect> {
        self.groups(range, None)
            .into_iter()
            .filter(|g| g.to - g.from > 0.0)
            .filter_map(|g| {
                let line = self.lines.get(g.line)?;
                let a = point(self.writing, g.from, line.cross.0);
                let b = point(self.writing, g.to, line.cross.1);
                let rect = Rect::covering([a, b])?;
                Some(SelectionRect {
                    quad: Quad::of(rect),
                    line: g.line,
                    direction: g.direction,
                })
            })
            .collect()
    }

    /// The underline of a composition standing over `range`, `active` its
    /// clause being converted, one segment a line and a run: under the
    /// baseline of a horizontal line, along the right edge of a vertical
    /// one's strip, where East Asian text is marked.
    #[must_use]
    pub fn composition_marks(
        &self,
        range: TextSpan,
        active: Option<TextSpan>,
    ) -> Vec<CompositionMark> {
        self.groups(range, active)
            .into_iter()
            .filter(|g| g.to - g.from > 0.0)
            .filter_map(|g| {
                let line = self.lines.get(g.line)?;
                let cross = match self.writing.axis() {
                    Axis::Horizontal => line.baseline + (line.cross.1 - line.baseline) / 3.0,
                    Axis::Vertical => line.cross.1,
                };
                Some(CompositionMark {
                    from: point(self.writing, g.from, cross),
                    to: point(self.writing, g.to, cross),
                    active: g.active,
                })
            })
            .collect()
    }

    /// `range`'s characters gathered by line, direction and whether
    /// `active` holds them, each group's extent along its line.
    fn groups(&self, range: TextSpan, active: Option<TextSpan>) -> Vec<Group> {
        let (start, end) = (self.clamp(range.start), self.clamp(range.end));
        let mut out: Vec<Group> = Vec::new();
        let mut last: Option<(usize, usize)> = None;
        for paragraph in start.paragraph..=end.paragraph {
            let Some(p) = self.paragraphs.get(paragraph) else {
                break;
            };
            let from = if paragraph == start.paragraph {
                start.offset
            } else {
                0
            };
            let to = if paragraph == end.paragraph {
                end.offset
            } else {
                p.text.len()
            };
            for offset in from..to.min(p.slots.len()) {
                let slot = p.slots[offset];
                let in_active = active.is_some_and(|a| a.holds(paragraph, offset));
                let (low, high) = (slot.lead.min(slot.trail), slot.lead.max(slot.trail));
                let follows = last == Some((paragraph, offset.wrapping_sub(1)));
                match out.last_mut() {
                    Some(g)
                        if follows
                            && g.line == slot.line
                            && g.direction == slot.direction
                            && g.active == in_active =>
                    {
                        g.from = g.from.min(low);
                        g.to = g.to.max(high);
                    }
                    _ => out.push(Group {
                        line: slot.line,
                        direction: slot.direction,
                        active: in_active,
                        from: low,
                        to: high,
                    }),
                }
                last = Some((paragraph, offset));
            }
        }
        out
    }

    /// The word `pos` is in, PowerPoint's (the white space after it
    /// included): what a double click selects. At a paragraph's end, its
    /// last word; an empty range in an empty paragraph.
    #[must_use]
    pub fn word_at(&self, pos: TextPos) -> TextSpan {
        let pos = self.clamp(pos);
        let Some(p) = self.paragraphs.get(pos.paragraph) else {
            return TextSpan::default();
        };
        let list = words(&p.text, &p.each_a_word);
        let found = list
            .iter()
            .find(|w| w.start <= pos.offset && pos.offset < w.end)
            .or_else(|| list.last().filter(|_| pos.offset >= p.text.len()));
        match found {
            Some(w) => TextSpan {
                start: TextPos::new(pos.paragraph, w.start),
                end: TextPos::new(pos.paragraph, w.end),
            },
            None => TextSpan::between(pos, pos),
        }
    }

    /// The characters `span` covers, paragraphs joined by line feeds and a line break
    /// (`\u{b}`) written as a line feed: what a copy of the selection gives.
    #[must_use]
    pub fn text(&self, span: TextSpan) -> String {
        let (start, end) = (self.clamp(span.start), self.clamp(span.end));
        let mut out = String::new();
        for p in start.paragraph..=end.paragraph {
            let Some(paragraph) = self.paragraphs.get(p) else {
                break;
            };
            if p > start.paragraph {
                out.push('\n');
            }
            let from = if p == start.paragraph {
                start.offset
            } else {
                0
            };
            let to = if p == end.paragraph {
                end.offset
            } else {
                paragraph.text.len()
            };
            out.extend(
                paragraph.text[from.min(to)..to]
                    .iter()
                    .map(|&c| if c == '\u{b}' { '\n' } else { c }),
            );
        }
        out
    }

    /// The paragraph `pos` is in, whole: what a triple click selects.
    #[must_use]
    pub fn paragraph_at(&self, pos: TextPos) -> TextSpan {
        let pos = self.clamp(pos);
        TextSpan {
            start: TextPos::new(pos.paragraph, 0),
            end: TextPos::new(pos.paragraph, self.paragraph_len(pos.paragraph)),
        }
    }

    /// The characters `before` and `after` `pos` (a paragraph's end
    /// counting as one, as it does in the text an input method reads):
    /// what an input method asks to delete around the caret (egui's
    /// `ImeEvent::DeleteSurrounding`).
    #[must_use]
    pub fn surrounding(&self, pos: TextPos, before: usize, after: usize) -> TextSpan {
        let pos = self.clamp(pos);
        let mut start = pos;
        for _ in 0..before {
            if start.offset > 0 {
                start.offset -= 1;
            } else if start.paragraph > 0 {
                start.paragraph -= 1;
                start.offset = self.paragraph_len(start.paragraph);
            } else {
                break;
            }
        }
        let mut end = pos;
        for _ in 0..after {
            if end.offset < self.paragraph_len(end.paragraph) {
                end.offset += 1;
            } else if end.paragraph + 1 < self.paragraphs.len() {
                end.paragraph += 1;
                end.offset = 0;
            } else {
                break;
            }
        }
        TextSpan::between(
            TextPos::new(start.paragraph, start.offset),
            TextPos::new(end.paragraph, end.offset),
        )
    }
}
