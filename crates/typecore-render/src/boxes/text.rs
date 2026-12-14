//! Where a drawn page's words stand: every character of its shapes and
//! table cells, the boxes covering a range of them, and the frames
//! PowerPoint turns and flies a part of the text by.
//!
//! The renderer records, for each body it draws when asked
//! ([`Renderer::records_text`]), the character boxes
//! `typeslides-text` reads off the drawing, in the body's frame, with the
//! map from that frame into its element's group. [`SlideText`] puts each
//! body on the page through its element's group as the display list
//! places it. A range is unioned where the words are laid out and mapped
//! afterwards: a box covering a turned frame is larger than what it holds,
//! so unioning boxes already mapped would cover more than the words.
//!
//! [`Renderer::records_text`]: crate::renderer::Renderer::records_text

use std::collections::BTreeMap;

use typecore_draw::{Affine, DisplayList, NodeKey, Rect};
use typecore_text::drawn::char_boxes::CharBox;
use typecore_text::drawn::item_breaks::ItemBreakFinding;
use typecore_text::editing::{EditBody, Placed};
use typecore_text::writing::Writing;

use super::keyed_groups;

/// One body's words as the renderer drew them.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedText {
    /// The key of the element the words are drawn in.
    pub key: String,
    /// The table cell the words are in, as its row and its place in the
    /// row (the way the author counts cells), both from 0; `None` for a
    /// shape's words.
    pub cell: Option<(usize, usize)>,
    /// The map from the body's frame, where the boxes are, into the space
    /// inside the element's group.
    pub at: Affine,
    /// How the body's words run in its frame.
    pub writing: Writing,
    /// Every character the body draws, in drawing order.
    pub boxes: Vec<CharBox>,
    /// Where every place of the body stands, drawn character or not: what
    /// a caret, a selection and an input method's composition are answered
    /// from.
    pub body: EditBody,
    /// Whether the words are the drawn part's own: false for the words of a
    /// template drawn under the part's (a master's or a layout's shape on a
    /// slide).
    pub own_part: bool,
}

/// A paragraph of one body whose forced breaks are not what the middle-dot
/// and parenthesis rule needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyedItemBreak {
    /// The key of the element the paragraph is drawn in.
    pub key: String,
    /// The table cell, as [`PlacedText::cell`] counts it.
    pub cell: Option<(usize, usize)>,
    pub finding: ItemBreakFinding,
}

/// One character of a page's words, on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideCharBox {
    /// The key of the element the character is drawn in.
    pub key: String,
    /// The table cell it is in, `None` for a shape's words.
    pub cell: Option<(usize, usize)>,
    /// The character, where it is in its body, and its box in the body's
    /// frame.
    pub char: CharBox,
    /// The box covering it on the page, in px from the top left, after
    /// every turn and scale the page places it under.
    pub rect: Rect,
}

/// A run of an element's words, as a document's animation names one
/// (`<p:bldP>`): by its paragraphs, by one run of one paragraph, or by
/// characters counted over the element's whole text in drawing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRange {
    /// Paragraphs `start` to `end`, both counted from 0 and both included.
    Paragraphs { start: usize, end: usize },
    /// One run of one paragraph, both counted from 0.
    Run { paragraph: usize, run: usize },
    /// Characters `start` to `end` over the element's whole text, both
    /// counted from 0 and both included.
    Characters { start: usize, end: usize },
}

impl TextRange {
    /// Whether the character `at`, the `index`th of the element's words, is
    /// in the range.
    fn holds(self, at: &CharBox, index: usize) -> bool {
        match self {
            Self::Paragraphs { start, end } => at.paragraph >= start && at.paragraph <= end,
            Self::Run { paragraph, run } => at.paragraph == paragraph && at.run == run,
            Self::Characters { start, end } => index >= start && index <= end,
        }
    }
}

/// How tall PowerPoint states the frame of a part of the text, in its font
/// size; see [`SlideText::part_frame`].
const PART_HEIGHT_EM: f64 = 1.5;

/// How much wider than its box, in font sizes, a part is flown in by; see
/// [`SlideText::part_flight`].
const FLIGHT_WIDTH_EM: f64 = 1.25;

/// How tall a part is flown in by, in font sizes.
const FLIGHT_HEIGHT_EM: f64 = 2.175;

/// One body's words and the map from its frame to the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OnSlide<'r> {
    pub key: &'r str,
    pub cell: Option<(usize, usize)>,
    pub at: Affine,
    pub boxes: &'r [CharBox],
    pub body: &'r EditBody,
    pub own_part: bool,
}

/// A drawn page's words put on the page once, to answer where many of
/// them stand.
pub struct SlideText<'r> {
    pub(crate) placed: Vec<OnSlide<'r>>,
}

impl<'r> SlideText<'r> {
    /// The words `placed` records, each body through its element's group as
    /// `list` places it. A body whose element `list` does not carry is
    /// left out.
    #[must_use]
    pub fn new(list: &DisplayList, placed: &'r [PlacedText]) -> Self {
        let inside: BTreeMap<NodeKey, Affine> = keyed_groups(list)
            .into_iter()
            .filter_map(|(at, group, _)| Some((group.key.clone()?, at.then(group.transform))))
            .collect();
        let placed = placed
            .iter()
            .filter_map(|p| {
                let key = NodeKey::new(p.key.as_str()).ok()?;
                let group = inside.get(&key)?;
                Some(OnSlide {
                    key: &p.key,
                    cell: p.cell,
                    at: group.then(p.at),
                    boxes: &p.boxes,
                    body: &p.body,
                    own_part: p.own_part,
                })
            })
            .collect();
        Self { placed }
    }

    /// The words of the page's own part alone ([`PlacedText::own_part`]): what a search of
    /// the page reads, leaving out the words of the templates drawn under the page's own.
    #[must_use]
    pub fn own(mut self) -> Self {
        self.placed.retain(|p| p.own_part);
        self
    }

    /// The words of the bodies whose element key `keep` keeps, alone: a search of a page that
    /// leaves some of its elements out (a template's placeholders, whose words are prompts for
    /// the pages using it).
    #[must_use]
    pub fn retain(mut self, keep: impl Fn(&str) -> bool) -> Self {
        self.placed.retain(|p| keep(p.key));
        self
    }

    /// The body of the shape `key` (of its table cell `cell`), answering
    /// the editing operations in page px; `None` where the page draws no
    /// such body. What it answers reads that body alone.
    #[must_use]
    pub fn body(&self, key: &str, cell: Option<(usize, usize)>) -> Option<Placed<'r>> {
        self.placed
            .iter()
            .find(|p| p.key == key && p.cell == cell)
            .map(|p| p.body.placed(p.at))
    }

    /// Every character of the page's shapes and table cells, in the order
    /// they are drawn.
    #[must_use]
    pub fn char_boxes(&self) -> Vec<SlideCharBox> {
        self.placed
            .iter()
            .flat_map(|p| {
                p.boxes.iter().map(|b| SlideCharBox {
                    key: p.key.to_owned(),
                    cell: p.cell,
                    char: *b,
                    rect: p.at.covering(b.rect),
                })
            })
            .collect()
    }

    /// The boxes covering characters `from` to `to` (`to` left out) of the
    /// shape `key`'s words, counted over its whole text in drawing order,
    /// one a line, in page px. A table's cells count their characters
    /// each over its own text, so a table answers none here; a search
    /// addresses its words by cell.
    #[must_use]
    pub fn range_boxes(&self, key: &str, from: usize, to: usize) -> Vec<Rect> {
        let mut out = Vec::new();
        for p in self.shape(key) {
            let picked = p.boxes.iter().skip(from).take(to.saturating_sub(from));
            out.extend(line_unions(p.at, picked));
        }
        out
    }

    /// The boxes covering `range` of the shape `key`'s words, one a line, in
    /// page px: what a text-range animation is cut to.
    #[must_use]
    pub fn text_range_boxes(&self, key: &str, range: TextRange) -> Vec<Rect> {
        let mut out = Vec::new();
        for p in self.shape(key) {
            let picked = p
                .boxes
                .iter()
                .enumerate()
                .filter(|(i, b)| range.holds(b, *i));
            out.extend(line_unions(p.at, picked.map(|(_, b)| b)));
        }
        out
    }

    /// The frame PowerPoint turns `range` of the shape `key`'s words about
    /// and cuts it by: across, the range's characters (the white space a
    /// word ends in included); down, 1.5 of the range's font size from the
    /// top of its line. Probe `anim-timing` slides 22 to 25 turn a word
    /// about a point 0.75 of its font size below the top of its line, in
    /// Calibri and Cambria at 40, 80 and 100 points alike. A range on
    /// several lines is the box covering its lines'.
    #[must_use]
    pub fn part_frame(&self, key: &str, range: TextRange) -> Option<Rect> {
        self.part_extent(key, range).map(|(rect, _)| rect)
    }

    /// The frame PowerPoint flies `range` in from or out to an edge of the
    /// page by: [`Self::part_frame`]'s centre, its width widened by 1.25 of
    /// the font size and its height 2.175 of it. Probe `anim-timing` pages
    /// 20 and 26 to 29 (Fly In by word from each side) start each word with
    /// this frame's edge on the page's edge, to within 3 px in Calibri at
    /// 40, 80 and 100 points from the left; from the top in Calibri at 80
    /// points only.
    #[must_use]
    pub fn part_flight(&self, key: &str, range: TextRange) -> Option<Rect> {
        let (rect, size) = self.part_extent(key, range)?;
        let (w, h) = (rect.width + FLIGHT_WIDTH_EM * size, FLIGHT_HEIGHT_EM * size);
        let (cx, cy) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        Some(Rect::new(cx - w / 2.0, cy - h / 2.0, w, h))
    }

    /// [`Self::part_frame`] and the font size it is a multiple of, in px.
    fn part_extent(&self, key: &str, range: TextRange) -> Option<(Rect, f64)> {
        let mut covered: Option<Rect> = None;
        let mut largest = 0.0_f64;
        for p in self.shape(key) {
            // Per line: its left, right and top, and its largest size.
            let mut lines: Vec<(usize, f64, f64, f64, f64)> = Vec::new();
            for (index, b) in p.boxes.iter().enumerate() {
                if !range.holds(b, index) {
                    continue;
                }
                let r = b.rect;
                match lines.last_mut() {
                    Some(line) if line.0 == b.line => {
                        line.1 = line.1.min(r.x);
                        line.2 = line.2.max(r.right());
                        line.3 = line.3.min(r.y);
                        line.4 = line.4.max(b.size);
                    }
                    _ => lines.push((b.line, r.x, r.right(), r.y, b.size)),
                }
            }
            for (_, left, right, top, size) in lines {
                largest = largest.max(size);
                let rect =
                    p.at.covering(Rect::new(left, top, right - left, PART_HEIGHT_EM * size));
                covered = Some(covered.map_or(rect, |c| c.union(rect)));
            }
        }
        covered.map(|rect| (rect, largest))
    }

    /// The bodies of the shape `key`: its own words, no table cell's.
    fn shape<'s>(&'s self, key: &'s str) -> impl Iterator<Item = &'s OnSlide<'r>> {
        self.placed
            .iter()
            .filter(move |p| p.key == key && p.cell.is_none())
    }
}

/// The boxes of `picked`, unioned a line at a time in the frame and each
/// line's union mapped by `at`.
pub(crate) fn line_unions<'b>(at: Affine, picked: impl Iterator<Item = &'b CharBox>) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut line: Option<(usize, Rect)> = None;
    for b in picked {
        line = match line {
            Some((index, rect)) if index == b.line => Some((index, rect.union(b.rect))),
            other => {
                if let Some((_, rect)) = other {
                    out.push(at.covering(rect));
                }
                Some((b.line, b.rect))
            }
        };
    }
    out.extend(line.map(|(_, rect)| at.covering(rect)));
    out
}
