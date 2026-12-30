//! One run's characters on a line placed as the glyphs the measurer shaped
//! for them, and a bullet's (SlideGlance 1's `text/path_mode/segment.rs`
//! and the bullet half of `run_attrs.rs`).

use std::ops::Range;

use typecore_font::fallback::CharacterGlyphs;
use typecore_font::shaping::tracked_advance_px;
use typecore_font::text_model::{ParagraphProperties, RunProperties};
use typecore_font::{
    FontStyle, TextMeasurer, is_cjk_codepoint, is_east_asian_language, shapes_right_to_left,
    split_run_by_script, visual_chars, visual_order,
};
use typecore_units::Pt;

use super::kashida::{KASHIDA, is_drawn_out, joints};
use super::spread::{Cluster, Opening, is_letter};
use super::upright::{Upright, digit_pairs};
use super::{DrawnGlyph, DrawnPiece, MATH_REFUSED, PieceKind};
use crate::math_measurer::math_markup;
use crate::paragraph_room::{bullet_as_drawn, bullet_font_size_pt, bullet_style};
use crate::text_block::PX_PER_PT;
use crate::text_wrap::{char_tracking_px, tracked_run_width};

/// The share of its size a run raised or lowered by `@baseline` is set at, in the layout
/// and the drawing alike. PowerPoint 16.113.4 for Mac drew such runs of 12, 24 and 48 pt
/// Calibri and 24 pt Noto Sans CJK KR at 8, 16 and 32 pt, and a line holding nothing else
/// stood where a line of that size stands (`testing/powerpoint-probes/ppt-findings`,
/// `scripts-*`).
pub const SCRIPT_SHARE: f64 = 2.0 / 3.0;

/// The extra advance PowerPoint gives each ASCII space of a run spelling
/// its East Asian characters out with spaces between them (`"평 가 항 목"`),
/// as a share of the size: such a deck means wide character spacing, and
/// PowerPoint draws those spaces about 0.4 em wide where the face's own
/// space is about 0.19 em (Freesentation 7 Bold). Only a run that is the
/// pattern whole takes it, so plain East Asian text is not widened.
pub(super) const LETTER_SPACING_TRICK_PAD_EM: f64 = 0.20;

/// The sizes a body draws its runs at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sizing {
    /// The size, in pt, a run stating none is set in.
    pub default_font_size: f64,
    /// The scale every size is drawn at.
    pub font_scale: f64,
}

impl Sizing {
    /// The size a run of `props` is drawn at, in pt.
    pub(super) fn of(self, props: &RunProperties) -> f64 {
        props.font_size.map_or(self.default_font_size, Pt::raw) * self.font_scale
    }

    /// The size a run of `props` has its line, its decorations and its
    /// highlight measured by, in pt ([`RunProperties::line_size`]).
    pub(super) fn of_line(self, props: &RunProperties) -> f64 {
        props.line_size().map_or(self.default_font_size, Pt::raw) * self.font_scale
    }
}

fn style_of(props: &RunProperties) -> FontStyle {
    FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    }
}

/// Whether `text` is East Asian characters spelt out with spaces between
/// them, at least three of them and nothing else.
pub(super) fn is_letter_spacing_trick(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 5 || !is_cjk_codepoint(u32::from(chars[0])) {
        return false;
    }
    let mut ea_count = 1;
    let mut i = 1;
    while i < chars.len() {
        if chars[i] != ' ' {
            return false;
        }
        while i < chars.len() && chars[i] == ' ' {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        if !is_cjk_codepoint(u32::from(chars[i])) {
            return false;
        }
        ea_count += 1;
        i += 1;
    }
    ea_count >= 3
}

/// The extra advance [`LETTER_SPACING_TRICK_PAD_EM`] gives `text` at
/// `size_px`.
fn letter_spacing_trick_extra(text: &str, size_px: f64) -> f64 {
    if !is_letter_spacing_trick(text) {
        return 0.0;
    }
    text.chars().filter(|c| *c == ' ').count() as f64 * size_px * LETTER_SPACING_TRICK_PAD_EM
}

/// How far a run of `props` drawn as `text` advances, in px: what the
/// line's width and the box a gradient is laid over are measured by.
pub(super) fn text_width(
    measurer: &dyn TextMeasurer,
    sizing: Sizing,
    text: &str,
    props: &RunProperties,
) -> f64 {
    let size = sizing.of(props);
    tracked_run_width(measurer, text, size, style_of(props), props, None)
        + letter_spacing_trick_extra(text, size * PX_PER_PT)
}

/// A run's pieces on a line, placed from `x = 0`, and how far they advance.
pub(super) struct Placed {
    pub pieces: Vec<DrawnPiece>,
    pub width: f64,
}

/// `text` of the run `run` with `props`, placed from `x = 0` on the line's
/// `baseline`; in a body standing its East Asian characters `upright`, each
/// such character in its own cell ([`super::upright`]).
pub(super) fn place_piece(
    measurer: &dyn TextMeasurer,
    sizing: Sizing,
    piece: (&str, &RunProperties, usize),
    line: (f64, bool),
    notes: &mut Vec<&'static str>,
) -> Placed {
    ShapedRun::new(measurer, sizing, piece, line, notes).placed
}

/// A run of a line: its pieces as its glyphs advance, and what a line spread over its column
/// ([`super::spread`]) places them from again.
pub(super) struct ShapedRun<'a> {
    pub placed: Placed,
    pub props: &'a RunProperties,
    run: usize,
    size_pt: f64,
    /// The baseline its glyphs stand on, a superscript's move included.
    y: f64,
    /// Its characters; `None` for an equation.
    characters: Option<Characters>,
}

/// A run's characters as they are drawn.
struct Characters {
    /// Its text, a tab as four spaces.
    text: String,
    glyphs: Vec<Option<CharacterGlyphs>>,
    /// How far each character advances, its run's spacing in it, px.
    advances: Vec<f64>,
    /// Whether its East Asian characters stand upright, each in a cell.
    upright: bool,
    /// What draws the run's words out, once it is asked for ([`ShapedRun::draw_out`]).
    kashida: Option<Kashida>,
}

/// A kashida of a run: its glyphs, and how far it advances, px.
struct Kashida {
    glyphs: CharacterGlyphs,
    advance: f64,
}

impl<'a> ShapedRun<'a> {
    /// [`place_piece`]'s run, shaped by `measurer`.
    pub(super) fn new(
        measurer: &dyn TextMeasurer,
        sizing: Sizing,
        (text, props, run): (&str, &'a RunProperties, usize),
        (baseline, upright): (f64, bool),
        notes: &mut Vec<&'static str>,
    ) -> Self {
        let size_pt = sizing.of(props);
        let mut shaped = Self {
            placed: Placed {
                pieces: Vec::new(),
                width: 0.0,
            },
            props,
            run,
            size_pt,
            y: baseline,
            characters: None,
        };
        if math_markup(props).is_some() {
            if let Some(equation) = measurer.atomic_run_box(props, size_pt) {
                let mut piece = shaped.piece(String::new(), equation.advance, Vec::new());
                piece.kind = PieceKind::Equation;
                shaped.placed = Placed {
                    pieces: vec![piece],
                    width: equation.advance,
                };
                return shaped;
            }
            notes.push(MATH_REFUSED);
        }
        let processed = text.replace('\t', "    ");
        shaped.y += script_offset_pt(props.baseline, size_pt / SCRIPT_SHARE) * PX_PER_PT;
        let glyphs = measurer.measure_run_glyphs(&processed, size_pt, style_of(props), props, None);
        let tracking = char_tracking_px(props);
        let characters = Characters {
            advances: (0..processed.chars().count())
                .map(|i| {
                    tracked_advance_px(glyphs.advances.get(i).copied().unwrap_or(0.0), tracking)
                })
                .collect(),
            text: processed,
            glyphs: glyphs.glyphs,
            upright,
            kashida: None,
        };
        shaped.placed = shaped.place(&characters, None);
        shaped.characters = Some(characters);
        shaped
    }

    /// A piece of `text` starting at `x = 0`, `width` px wide.
    fn piece(&self, text: String, width: f64, glyphs: Vec<DrawnGlyph>) -> DrawnPiece {
        DrawnPiece {
            run: self.run,
            kind: PieceKind::Text,
            text,
            props: self.props.clone(),
            x: 0.0,
            width,
            baseline: self.y,
            size_pt: self.size_pt,
            glyphs,
        }
    }

    /// `characters` placed from `x = 0`, with what each takes of its line's room (`widened`) on
    /// a line spread over its column.
    ///
    /// A raised or lowered run is set at [`SCRIPT_SHARE`] of its stated size
    /// ([`script_offset_pt`] places it). A run of several scripts is drawn part by part in
    /// visual order, each part from the glyphs the run was shaped into whole,
    /// so the theme face a Han part takes is the one the run's kana or Hangul
    /// chose ([`typecore_font::ScriptFontContext::fallback_for_run`]); a
    /// part the shaper laid right to left stands its characters right to left.
    fn place(&self, characters: &Characters, widened: Option<&Widened<'_>>) -> Placed {
        let props = self.props;
        let along = Along {
            glyphs: &characters.glyphs,
            advances: &characters.advances,
            widened,
        };
        // A spread line widens the spaces of a spelt-out run as any other's.
        let boost = if widened.is_none() && is_letter_spacing_trick(&characters.text) {
            self.size_pt * PX_PER_PT * LETTER_SPACING_TRICK_PAD_EM
        } else {
            0.0
        };
        if characters.upright {
            let (pieces, width) = super::upright::place(&Upright {
                text: &characters.text,
                props,
                run: self.run,
                y: self.y,
                size_pt: self.size_pt,
                along,
                boost,
            });
            return Placed { pieces, width };
        }
        let parts = split_run_by_script(&characters.text, props.lang.as_deref());
        let mut ranges = Vec::with_capacity(parts.len());
        let mut at = 0;
        for part in &parts {
            let count = part.text.chars().count();
            ranges.push(at..at + count);
            at += count;
        }
        let texts: Vec<&str> = parts.iter().map(|p| p.text.as_str()).collect();
        let mut pen = 0.0;
        let mut glyphs = Vec::new();
        for index in visual_order(&texts, props.right_to_left.unwrap_or(false)) {
            let (Some(part), Some(range)) = (parts.get(index), ranges.get(index)) else {
                continue;
            };
            // A part of spaces in a spelt-out run takes its boost half before
            // and half after, so a centred line stays optically centred.
            let part_boost =
                if boost > 0.0 && !part.script.is_ea() && part.text.chars().all(|c| c == ' ') {
                    boost * part.text.chars().count() as f64
                } else {
                    0.0
                };
            pen += part_boost / 2.0;
            let width = along.width(range.clone());
            place_chars(
                &along,
                range.clone(),
                (pen, self.y, shapes_right_to_left(&part.text)),
                &mut glyphs,
            );
            pen += width + part_boost / 2.0;
        }
        Placed {
            pieces: vec![self.piece(characters.text.clone(), pen, glyphs)],
            width: pen,
        }
    }

    /// How far it advances, the room of a spelt-out run's spaces ([`LETTER_SPACING_TRICK_PAD_EM`])
    /// left out, px: what a line spread over its column holds of it.
    pub(super) fn advance(&self) -> f64 {
        self.characters
            .as_ref()
            .map_or(self.placed.width, |c| c.advances.iter().sum())
    }

    /// Measures what draws its words out, where it holds words that are.
    pub(super) fn draw_out(&mut self, measurer: &dyn TextMeasurer) {
        let Some(characters) = &mut self.characters else {
            return;
        };
        if !characters.text.chars().any(is_drawn_out) {
            return;
        }
        let drawn = measurer.measure_run_glyphs(
            KASHIDA.encode_utf8(&mut [0; 4]),
            self.size_pt,
            style_of(self.props),
            self.props,
            None,
        );
        characters.kashida = drawn
            .glyphs
            .into_iter()
            .next()
            .flatten()
            .zip(drawn.advances.first().copied())
            .map(|(glyphs, advance)| Kashida { glyphs, advance });
    }

    /// The clusters its characters are drawn in, in text order: what a spread line widens.
    pub(super) fn clusters(&self) -> Vec<Cluster> {
        let em = self.size_pt * PX_PER_PT;
        let Some(characters) = &self.characters else {
            // An equation counts among the letters of East Asian text.
            return vec![Cluster {
                ch: None,
                width: self.placed.width,
                em,
                east_asian: true,
                letters: 1,
                joint: None,
                kashida: None,
            }];
        };
        let chars: Vec<char> = characters.text.chars().collect();
        let kashida = characters.kashida.as_ref().map(|k| k.advance);
        let joints = match kashida {
            Some(_) => joints(&chars),
            None => vec![None; chars.len()],
        };
        let east_asian = is_east_asian_language(self.props.lang.as_deref());
        characters
            .clusters(self.props)
            .into_iter()
            .map(|range| Cluster {
                ch: chars.get(range.start).copied(),
                joint: joints.get(range.start).copied().flatten(),
                width: characters
                    .advances
                    .get(range.clone())
                    .unwrap_or_default()
                    .iter()
                    .sum(),
                em,
                east_asian,
                letters: chars
                    .get(range.start)
                    .map_or(1, |&ch| characters.letters(range.start, ch)),
                kashida,
            })
            .collect()
    }

    /// Places it again, each of its [`Self::clusters`] with what `openings` gives it of the line's
    /// room.
    pub(super) fn widen(&mut self, openings: &[Opening]) {
        let Some(characters) = self.characters.take() else {
            self.placed.width += openings.iter().map(|o| o.after).sum::<f64>();
            return;
        };
        let mut widened = Widened {
            openings: vec![Opening::default(); characters.advances.len()],
            text: characters.text.chars().collect(),
            kashida: characters.kashida.as_ref(),
        };
        for (range, opening) in characters.clusters(self.props).iter().zip(openings) {
            if let Some(last) = widened.openings.get_mut(range.end - 1) {
                *last = *opening;
            }
        }
        self.placed = self.place(&characters, Some(&widened));
        self.characters = Some(characters);
    }
}

impl Characters {
    /// The clusters the characters are drawn in: a character and those after it that carry no
    /// glyphs of their own (a ligature's later letters, a combining mark), or two digits standing
    /// side by side in an upright column.
    fn clusters(&self, props: &RunProperties) -> Vec<Range<usize>> {
        let pairs = match self.upright && props.kumimoji == Some(true) {
            true => digit_pairs(&self.text, props),
            false => Vec::new(),
        };
        let mut out: Vec<Range<usize>> = Vec::with_capacity(self.advances.len());
        let mut at = 0;
        while at < self.advances.len() {
            let end = pairs.iter().find(|pair| pair.start == at).map_or_else(
                || cluster_end(&self.glyphs, at, self.advances.len()),
                |p| p.end,
            );
            out.push(at..end);
            at = end;
        }
        out
    }
}

impl Characters {
    /// How many letters the cluster starting at character `at`, a `ch`, counts as ([`is_letter`]).
    fn letters(&self, at: usize, ch: char) -> usize {
        let glyphs = match self.glyphs.get(at) {
            Some(Some(drawn)) => drawn.glyphs.as_slice(),
            _ => &[],
        };
        let letters = glyphs.iter().filter(|g| is_letter(ch, g.advance));
        letters.count().max(1)
    }
}

/// Where the cluster character `at` starts ends, before `end`.
fn cluster_end(glyphs: &[Option<CharacterGlyphs>], at: usize, end: usize) -> usize {
    (at + 1..end)
        .find(|&k| !matches!(glyphs.get(k), Some(Some(drawn)) if drawn.glyphs.is_empty()))
        .unwrap_or(end)
}

/// What the characters of a run take of the room of a line spread over its column.
pub(super) struct Widened<'a> {
    /// What each cluster takes, on the last of its characters.
    openings: Vec<Opening>,
    /// The characters.
    text: Vec<char>,
    kashida: Option<&'a Kashida>,
}

/// The characters of a run along its line: their glyphs, their advances and what they take of
/// the line's room.
#[derive(Clone, Copy)]
pub(super) struct Along<'a> {
    pub glyphs: &'a [Option<CharacterGlyphs>],
    pub advances: &'a [f64],
    pub widened: Option<&'a Widened<'a>>,
}

impl Along<'_> {
    /// How far the characters `range` reach along the line, what they take of its room in it.
    pub(super) fn width(&self, range: Range<usize>) -> f64 {
        let openings = self.widened.and_then(|w| w.openings.get(range.clone()));
        let opened: f64 = openings.unwrap_or_default().iter().map(|o| o.after).sum();
        self.advance(range) + opened
    }

    /// How far the glyphs of the characters `range` advance.
    pub(super) fn advance(&self, range: Range<usize>) -> f64 {
        self.advances.get(range).unwrap_or_default().iter().sum()
    }

    /// What the cluster whose last character is `last` takes of the line's room.
    fn opening(&self, last: usize) -> Opening {
        let openings = self.widened.map(|w| w.openings.as_slice());
        openings
            .and_then(|o| o.get(last))
            .copied()
            .unwrap_or_default()
    }
}

/// How far below the line's baseline a run shifted by `baseline` percent
/// stands, in pt, `stated_pt` being the size it states (before
/// [`SCRIPT_SHARE`]): a raised run stands the shift's share of that size
/// above it, a lowered one that share less a point below it, each in whole
/// points as the line's baseline is.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/ppt-findings`,
/// `scripts-12`, `scripts-24`, `scripts-48`, `scripts-noto-24`): Calibri at 12, 24 and
/// 48 pt raised by 10, 30, 50 and 100 % stood 1, 4, 6 and 12; 2, 7, 12 and 24; 5, 14, 24
/// and 48 pt above the line, and lowered by 10, 25, 40 and 50 % stood 0, 2, 4 and 5;
/// 1, 5, 9 and 11; 4, 11, 18 and 23 pt below it; Noto Sans CJK KR at 24 pt as Calibri.
#[must_use]
pub fn script_offset_pt(baseline: f64, stated_pt: f64) -> f64 {
    let shift = (baseline / 100.0 * stated_pt).abs().round();
    if baseline > 0.0 {
        -shift
    } else if baseline < 0.0 {
        (shift - 1.0).max(0.0)
    } else {
        0.0
    }
}

/// The glyphs of the characters `range` of a shaped run, laid from `left`
/// on the baseline `y`: in text order, or for a part shaped right to left
/// with its first character's cluster at the right.
///
/// A cluster is a character carrying glyphs and the characters after it
/// that carry none of their own (a ligature's later letters, a combining
/// mark); its glyphs stand from its left edge. What it takes of its line's
/// room stands after it in the order it is read, a space's own with it, or
/// after each of its letters ([`Opening::between`]).
pub(super) fn place_chars(
    along: &Along<'_>,
    range: Range<usize>,
    (left, y, rtl): (f64, f64, bool),
    out: &mut Vec<DrawnGlyph>,
) {
    let width = along.width(range.clone());
    let mut logical = 0.0;
    let mut k = range.start;
    while k < range.end {
        let end = cluster_end(along.glyphs, k, range.end);
        let opening = along.opening(end - 1);
        let cell = along.width(k..end);
        let first = along.widened.and_then(|w| w.text.get(k)).copied();
        let space = first.is_some_and(char::is_whitespace);
        let cell_left = if rtl {
            left + width - logical - cell
        } else {
            left + logical
        };
        let cluster_left = if rtl && !space {
            cell_left + opening.after
        } else {
            cell_left
        };
        if let Some(Some(drawn)) = along.glyphs.get(k) {
            let own = out.len();
            stand(drawn, (cluster_left, y), k, out);
            if let Some(first) = first {
                stand_apart(&mut out[own..], first, opening.between);
            }
        }
        if rtl && let Some(kashida) = along.widened.and_then(|w| w.kashida) {
            // The first touches the letter it draws out, the others the letter after it.
            for i in 0..opening.kashidas {
                let x = match i {
                    0 => cluster_left - kashida.advance,
                    _ => cell_left + (i - 1) as f64 * kashida.advance,
                };
                stand(&kashida.glyphs, (x, y), k, out);
            }
        }
        logical += cell;
        k = end;
    }
}

/// The glyphs of the character `cluster` of a run, from `(x, y)`.
fn stand(drawn: &CharacterGlyphs, (x, y): (f64, f64), cluster: usize, out: &mut Vec<DrawnGlyph>) {
    out.extend(drawn.glyphs.iter().map(|g| DrawnGlyph {
        face: drawn.face.clone(),
        id: g.id,
        cluster,
        x: x + g.x,
        y: y + g.y,
        advance: g.advance,
        rotate: 0.0,
    }));
}

/// Moves the letters of one cluster, starting with `first`, `between` px apart ([`is_letter`]). A
/// mark that does not advance stands where the letter before it does.
fn stand_apart(glyphs: &mut [DrawnGlyph], first: char, between: f64) {
    let (mut letters, mut before) = (0, 0);
    for glyph in glyphs {
        if glyph.advance > 0.0 {
            before = letters;
        }
        glyph.x += between * f64::from(before);
        letters += i32::from(is_letter(first, glyph.advance));
    }
}

/// `placed`'s pieces moved `dx` along their line.
pub(super) fn shifted_all(placed: Placed, dx: f64) -> Vec<DrawnPiece> {
    placed.pieces.into_iter().map(|p| shifted(p, dx)).collect()
}

/// `piece` moved `dx` along its line.
pub(super) fn shifted(mut piece: DrawnPiece, dx: f64) -> DrawnPiece {
    piece.x += dx;
    for glyph in &mut piece.glyphs {
        glyph.x += dx;
    }
    piece
}

/// A bullet's glyphs drawn from `x` on `baseline` beside text of
/// `text_size_pt`, and its size: in the face, the weight and the slant its
/// width was measured in ([`bullet_as_drawn`], [`bullet_style`]), else the
/// first run's families; unkerned and untracked. A number written in a right-to-left script reads in its
/// paragraph's direction ([`visual_chars`]).
pub(super) fn bullet_glyphs(
    measurer: &dyn TextMeasurer,
    text: &str,
    para: &ParagraphProperties,
    first_run: Option<&RunProperties>,
    text_size_pt: f64,
    (x, baseline): (f64, f64),
) -> (Vec<DrawnGlyph>, f64) {
    let size = bullet_font_size_pt(para, text_size_pt);
    let style = bullet_style(para, first_run);
    let shaped_in = |text: &str, family: Option<String>, family_ea: Option<String>| {
        let props = RunProperties {
            font_family: family,
            font_family_ea: family_ea,
            bold: Some(style.bold),
            italic: Some(style.italic),
            ..RunProperties::default()
        };
        measurer.measure_run_glyphs(text, size, style, &props, None)
    };
    let run_family = || first_run.and_then(|run| run.font_family.clone());
    let run_family_ea = || first_run.and_then(|run| run.font_family_ea.clone());
    // A symbol face no face answers for draws the characters its letters
    // stand for, in the run's faces.
    let (text, face) = bullet_as_drawn(text, para, first_run, size, measurer);
    let text = text.as_ref();
    // A `buFont` names the bullet's face in both slots: PowerPoint 16.114
    // drew `§` and `■` bullets in their `buFont` (Wingdings, Arial) though a
    // run draws both in its East Asian face (`vertical-text`, `bullets`).
    let mut shaped = match face {
        Some(font) => shaped_in(text, Some(font.to_owned()), Some(font.to_owned())),
        None => shaped_in(text, run_family(), run_family_ea()),
    };
    // A `buFont` no face answers for (pptxgenjs writes `+mj-lt` beside
    // every number) draws in the run's own face, as the run's text does.
    if face.is_some() && shaped.glyphs.iter().all(Option::is_none) {
        shaped = shaped_in(text, run_family(), run_family_ea());
    }
    let mut glyphs = Vec::new();
    if shapes_right_to_left(text) {
        let mut along = x;
        for k in visual_chars(text, para.rtl) {
            if let Some(Some(drawn)) = shaped.glyphs.get(k) {
                stand(drawn, (along, baseline), k, &mut glyphs);
            }
            along += shaped.advances.get(k).copied().unwrap_or(0.0);
        }
    } else {
        place_chars(
            &Along {
                glyphs: &shaped.glyphs,
                advances: &shaped.advances,
                widened: None,
            },
            0..text.chars().count(),
            (x, baseline, false),
            &mut glyphs,
        );
    }
    (glyphs, size)
}
