//! Where a place stands, which place a point picks, and where a caret
//! moves: by grapheme, word, line, paragraph or to an edge.

use slideglance_draw::Point;

use super::words::{grapheme_bounds, words};
use super::{Affinity, Caret, EditBody, TextPos, next_line, point, split};
use crate::writing::Direction;

/// How close, in px, two carets stand to be taken as standing together: a
/// point mapped onto a turned slide and back lands a rounding error off.
const TIE: f64 = 1e-6;

/// How far a caret moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// One user-perceived character (a grapheme cluster).
    Grapheme,
    /// To the end of a word going forward, its start going back.
    Word,
    /// To the next or the previous line, keeping its place along the line.
    Line,
    /// To the start or the end of the line, whatever the heading.
    LineStart,
    LineEnd,
    /// To the end of the paragraph going forward (the next one's end at
    /// its end), its start going back.
    Paragraph,
    /// To the body's first or last place, whatever the heading.
    BodyStart,
    BodyEnd,
}

/// Which way a caret moves: in reading order, or toward smaller (`Left`)
/// or larger (`Right`) coordinates on the axis the moved-along lines lie
/// on (down a vertical line is `Right`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Heading {
    Forward,
    Backward,
    Left,
    Right,
}

/// A caret's place and, while it moves from line to line, the place along
/// the line it keeps to (a line shorter than the last does not move it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cursor {
    pub pos: TextPos,
    /// Where along the line the caret started moving between lines, in
    /// frame px; `None` until it does.
    pub goal: Option<f64>,
}

impl From<TextPos> for Cursor {
    fn from(pos: TextPos) -> Self {
        Self { pos, goal: None }
    }
}

/// Where a place's caret stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub line: usize,
    pub along: f64,
    pub direction: Direction,
}

impl EditBody {
    /// Where `pos`'s caret stands: before the character after it (its
    /// leading edge), after the character before it (its trailing edge) at
    /// the end of a paragraph or where `pos` leans upstream (the end of a
    /// line it wraps after, the edge of a run of the other direction), at
    /// the start of the line after a line break, at the blank line of an
    /// empty paragraph. `None` for a body with no line.
    pub(super) fn place(&self, pos: TextPos) -> Option<Place> {
        let pos = self.clamp(pos);
        let p = self.paragraphs.get(pos.paragraph)?;
        let n = p.text.len();
        if n == 0 {
            let line = *p.lines.first()?;
            return Some(Place {
                line,
                along: self.lines.get(line)?.blank.unwrap_or(0.0),
                direction: p.direction,
            });
        }
        if pos.offset >= n {
            let last = p.slots[n - 1];
            if p.text[n - 1] == '\n'
                && let Some(line) = next_line(&p.lines, last.line)
            {
                return Some(Place {
                    line,
                    along: self.lines[line].blank.unwrap_or(last.trail),
                    direction: p.direction,
                });
            }
            return Some(Place {
                line: last.line,
                along: last.trail,
                direction: last.direction,
            });
        }
        let at = p.slots[pos.offset];
        if pos.affinity == Affinity::Upstream && pos.offset > 0 && p.text[pos.offset - 1] != '\n' {
            let prev = p.slots[pos.offset - 1];
            if prev.line == at.line && (prev.trail - at.lead).abs() <= TIE {
                return Some(Place {
                    line: at.line,
                    along: at.lead,
                    direction: at.direction,
                });
            }
            return Some(Place {
                line: prev.line,
                along: prev.trail,
                direction: prev.direction,
            });
        }
        Some(Place {
            line: at.line,
            along: at.lead,
            direction: at.direction,
        })
    }

    /// The caret at `pos`, across its line's strip in frame px; `None` for
    /// a body with no line.
    #[must_use]
    pub fn caret(&self, pos: TextPos) -> Option<Caret> {
        let place = self.place(pos)?;
        let line = self.lines.get(place.line)?;
        Some(Caret {
            from: point(self.writing, place.along, line.cross.0),
            to: point(self.writing, place.along, line.cross.1),
            direction: place.direction,
        })
    }

    /// The place nearest the frame point `at`: on the line whose strip
    /// holds it (the nearest line otherwise), the place whose caret is
    /// nearest along the line, leaning upstream where that is the end of a
    /// line the paragraph wraps after.
    #[must_use]
    pub fn hit(&self, at: Point) -> TextPos {
        let (along, cross) = split(
            self.writing,
            slideglance_draw::Rect::new(at.x, at.y, 0.0, 0.0),
        );
        let Some(line) = self.nearest_line(cross.0, along.0) else {
            return self.start();
        };
        self.nearest_on(line, along.0)
            .unwrap_or_else(|| TextPos::new(self.lines[line].paragraph, 0))
    }

    /// The line whose strip is nearest `cross` across the lines' axis; of
    /// lines standing side by side (in columns), the one whose words are
    /// nearest `along`.
    fn nearest_line(&self, cross: f64, along: f64) -> Option<usize> {
        let gap = |at: f64, (from, to): (f64, f64)| {
            if at < from {
                from - at
            } else if at > to {
                at - to
            } else {
                0.0
            }
        };
        let mut best: Option<(usize, f64, f64)> = None;
        for (index, line) in self.lines.iter().enumerate() {
            let (d, side) = (gap(cross, line.cross), gap(along, line.along));
            let nearer = best.is_none_or(|(_, held, held_side)| {
                d < held - TIE || ((d - held).abs() <= TIE && side < held_side)
            });
            if nearer {
                best = Some((index, d, side));
            }
        }
        best.map(|(index, _, _)| index)
    }

    /// The place on `line` whose caret is nearest `along`; of places whose
    /// carets stand together (a line break the line ends in, which takes
    /// no room, and the place after it), the last in text order.
    fn nearest_on(&self, line: usize, along: f64) -> Option<TextPos> {
        let mut best: Option<(TextPos, f64)> = None;
        for (pos, at) in self.on_line(line) {
            let d = (at - along).abs();
            if best.is_none_or(|(_, held)| d <= held + TIE) {
                best = Some((pos, d.min(best.map_or(d, |(_, held)| held))));
            }
        }
        best.map(|(pos, _)| pos)
    }

    /// Every place at a grapheme boundary whose caret stands on `line`,
    /// with where it stands along the line, in text order.
    pub(super) fn on_line(&self, line: usize) -> Vec<(TextPos, f64)> {
        let Some(l) = self.lines.get(line) else {
            return Vec::new();
        };
        let Some(p) = self.paragraphs.get(l.paragraph) else {
            return Vec::new();
        };
        let mut out: Vec<(TextPos, f64)> = Vec::new();
        for offset in grapheme_bounds(&p.text) {
            let down = TextPos::new(l.paragraph, offset);
            let up = down.leaning(Affinity::Upstream);
            let placed_down = self.place(down);
            if let Some(place) = placed_down
                && place.line == line
            {
                out.push((down, place.along));
            }
            if let Some(place) = self.place(up)
                && place.line == line
                && placed_down != Some(place)
            {
                out.push((up, place.along));
            }
        }
        out
    }

    /// Where `from` moves by `unit` toward `heading`.
    #[must_use]
    pub fn move_caret(&self, from: Cursor, unit: Unit, heading: Heading) -> Cursor {
        let pos = self.clamp(from.pos);
        if self.paragraphs.is_empty() {
            return Cursor::default();
        }
        let direction = self.paragraphs[pos.paragraph].direction;
        let moved = match unit {
            Unit::Grapheme => match heading {
                Heading::Forward => self.grapheme_step(pos, true),
                Heading::Backward => self.grapheme_step(pos, false),
                Heading::Left | Heading::Right => self.visual_step(pos, heading, direction),
            },
            Unit::Word => self.word_step(pos, self.along_forward(heading, direction)),
            Unit::Line => return self.line_step(from, pos, self.lines_forward(heading)),
            Unit::LineStart => self.line_edge(pos, false),
            Unit::LineEnd => self.line_edge(pos, true),
            Unit::Paragraph => self.paragraph_step(pos, self.along_forward(heading, direction)),
            Unit::BodyStart => self.start(),
            Unit::BodyEnd => self.end(),
        };
        Cursor::from(moved)
    }

    /// Whether `heading` reads forward along a line of a paragraph reading
    /// `direction`: `Right` is forward where characters advance toward
    /// larger coordinates.
    fn along_forward(&self, heading: Heading, direction: Direction) -> bool {
        match heading {
            Heading::Forward => true,
            Heading::Backward => false,
            Heading::Right => self.writing.advance_sign(direction) > 0.0,
            Heading::Left => self.writing.advance_sign(direction) < 0.0,
        }
    }

    /// Whether `heading` goes to the next line: `Right` where each line
    /// stands right of (or below) the last.
    fn lines_forward(&self, heading: Heading) -> bool {
        match heading {
            Heading::Forward => true,
            Heading::Backward => false,
            Heading::Right => self.writing.lines.sign() > 0.0,
            Heading::Left => self.writing.lines.sign() < 0.0,
        }
    }

    /// One grapheme on in text order, across paragraph ends.
    fn grapheme_step(&self, pos: TextPos, forward: bool) -> TextPos {
        let p = &self.paragraphs[pos.paragraph];
        let bounds = grapheme_bounds(&p.text);
        if forward {
            match bounds.into_iter().find(|b| *b > pos.offset) {
                Some(b) => TextPos::new(pos.paragraph, b),
                None if pos.paragraph + 1 < self.paragraphs.len() => {
                    TextPos::new(pos.paragraph + 1, 0)
                }
                None => TextPos::new(pos.paragraph, p.text.len()),
            }
        } else {
            match bounds.into_iter().rev().find(|b| *b < pos.offset) {
                Some(b) => TextPos::new(pos.paragraph, b),
                None if pos.paragraph > 0 => {
                    let prev = pos.paragraph - 1;
                    TextPos::new(prev, self.paragraph_len(prev))
                }
                None => TextPos::new(pos.paragraph, 0),
            }
        }
    }

    /// The place beside `pos`'s caret on its line toward `heading`, as the
    /// line shows it; past the line's end, one grapheme on in the reading
    /// order that heading takes.
    fn visual_step(&self, pos: TextPos, heading: Heading, direction: Direction) -> TextPos {
        let Some(place) = self.place(pos) else {
            return pos;
        };
        let right = heading == Heading::Right;
        let mut found: Option<(TextPos, f64)> = None;
        for (candidate, at) in self.on_line(place.line) {
            let beyond = if right {
                at > place.along + TIE
            } else {
                at < place.along - TIE
            };
            // Of places shown together (the two ends of a run of the
            // other direction), the one nearest in the text.
            let nearer = found.is_none_or(|(held, held_at)| {
                let level = (at - held_at).abs() <= TIE;
                let closer = !level && if right { at < held_at } else { at > held_at };
                closer
                    || (level
                        && candidate.offset.abs_diff(pos.offset) < held.offset.abs_diff(pos.offset))
            });
            if beyond && nearer {
                found = Some((candidate, at));
            }
        }
        match found {
            Some((candidate, _)) => candidate,
            None => self.grapheme_step(pos, self.along_forward(heading, direction)),
        }
    }

    /// To the end of the word `pos` is in or the next one going forward,
    /// to the start of the word before going back; PowerPoint's words.
    fn word_step(&self, pos: TextPos, forward: bool) -> TextPos {
        let p = &self.paragraphs[pos.paragraph];
        let list = words(&p.text, &p.each_a_word);
        if forward {
            if let Some(w) = list.iter().find(|w| w.text_end > pos.offset) {
                return TextPos::new(pos.paragraph, w.text_end);
            }
            if pos.offset < p.text.len() || pos.paragraph + 1 >= self.paragraphs.len() {
                return TextPos::new(pos.paragraph, p.text.len());
            }
            let next = &self.paragraphs[pos.paragraph + 1];
            let end = words(&next.text, &next.each_a_word)
                .first()
                .map_or(0, |w| w.text_end);
            TextPos::new(pos.paragraph + 1, end)
        } else {
            if let Some(w) = list.iter().rev().find(|w| w.start < pos.offset) {
                return TextPos::new(pos.paragraph, w.start);
            }
            if pos.offset > 0 || pos.paragraph == 0 {
                return TextPos::new(pos.paragraph, 0);
            }
            let prev = &self.paragraphs[pos.paragraph - 1];
            let start = words(&prev.text, &prev.each_a_word)
                .last()
                .map_or(0, |w| w.start);
            TextPos::new(pos.paragraph - 1, start)
        }
    }

    /// The place on the next (or previous) line nearest the caret's goal
    /// along the line; the body's end (or start) from its last (first)
    /// line.
    fn line_step(&self, from: Cursor, pos: TextPos, forward: bool) -> Cursor {
        let Some(place) = self.place(pos) else {
            return Cursor::from(pos);
        };
        let goal = from.goal.unwrap_or(place.along);
        let target = if forward {
            Some(place.line + 1).filter(|l| *l < self.lines.len())
        } else {
            place.line.checked_sub(1)
        };
        match target.and_then(|line| self.nearest_on(line, goal)) {
            Some(moved) => Cursor {
                pos: moved,
                goal: Some(goal),
            },
            None if forward => Cursor::from(self.end()),
            None => Cursor::from(self.start()),
        }
    }

    /// The first (or last) place in text order on the line `pos`'s caret
    /// stands on: before a line break a line ends in, after the space a
    /// wrapped line ends in, leaning upstream.
    fn line_edge(&self, pos: TextPos, end: bool) -> TextPos {
        let Some(place) = self.place(pos) else {
            return pos;
        };
        let places = self.on_line(place.line).into_iter().map(|(p, _)| p);
        let edge = if end { places.max() } else { places.min() };
        edge.unwrap_or(pos)
    }

    /// To the end of the paragraph going forward (the next one's end from
    /// its end), its start going back (the previous one's from its start).
    fn paragraph_step(&self, pos: TextPos, forward: bool) -> TextPos {
        let n = self.paragraph_len(pos.paragraph);
        if forward {
            if pos.offset < n || pos.paragraph + 1 >= self.paragraphs.len() {
                TextPos::new(pos.paragraph, n)
            } else {
                let next = pos.paragraph + 1;
                TextPos::new(next, self.paragraph_len(next))
            }
        } else if pos.offset > 0 || pos.paragraph == 0 {
            TextPos::new(pos.paragraph, 0)
        } else {
            TextPos::new(pos.paragraph - 1, 0)
        }
    }
}
