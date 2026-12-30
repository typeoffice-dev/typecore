//! The room a line of a justified or distributed paragraph leaves in its column, spread over the
//! line (`<a:pPr @algn>` `just`, `justLow`, `dist` and `thaiDist`).
//!
//! The lines are broken as those of a left-aligned paragraph are and nothing is measured again:
//! a line is its clusters, and each takes some of the room after it. Read from the glyphs of the
//! PDF PowerPoint 16.114 for Mac saves (`testing/powerpoint-probes/justified-text`):
//!
//! - `just` and `dist` give a space half its run's size first, then every cluster that opens the
//!   same share. Under `dist` every letter opens; under `just` a letter whose run, or the run of
//!   the cluster after it, is in Korean, Japanese or Chinese. A letter of a script that is
//!   shaped (Thai, Devanagari, Arabic, Hebrew) opens in neither, nor does the letter before one.
//! - `justLow` and `thaiDist` widen the spaces by their own widths, none of them among words of a
//!   shaped script. An Arabic word takes its share as kashidas in one of its joints
//!   ([`super::kashida`]), and a line of Thai, Devanagari or Hebrew alone opens letter by letter
//!   under `thaiDist`, the letters of one cluster too ([`is_letter`]).
//! - The last cluster of a line and the spaces before its first word open nowhere.

use std::ops::Range;

use typecore_font::is_cjk_codepoint;
use typecore_font::text_measure::{Script, classify_script};
use typecore_font::text_model::ParagraphAlignment;

use super::kashida::Joint;

/// The width a space is given before the clusters of a line share what is left, as a share of its
/// run's size.
const SPACE_EM: f64 = 0.5;

/// One cluster of a line, in the order of its text: a character and what is drawn with it, or an
/// equation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cluster {
    /// Its first character; `None` for an equation.
    pub ch: Option<char>,
    /// How far it advances, its run's spacing in it, in px.
    pub width: f64,
    /// The size of its run, in px.
    pub em: f64,
    /// Whether its run is in Korean, Japanese or Chinese.
    pub east_asian: bool,
    /// How many of its glyphs are letters where a line opens letter by letter ([`is_letter`]).
    pub letters: usize,
    /// The joint before it.
    pub joint: Option<Joint>,
    /// How wide a kashida of its run is, in px; `None` where its face draws none.
    pub kashida: Option<f64>,
}

impl Cluster {
    /// Whether it is a space that widens: a space or a no-break space.
    fn is_space(&self) -> bool {
        matches!(self.ch, Some(' ' | '\u{A0}'))
    }

    /// The script of its letter; `None` for a character every script writes.
    fn writing(&self) -> Option<Writing> {
        match self.ch {
            Some(ch) => Writing::of(ch),
            None => Some(Writing::Plain),
        }
    }
}

/// What a cluster takes of its line's room.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Opening {
    /// How much further the next cluster stands, in px.
    pub after: f64,
    /// What of `after` follows each letter of the cluster rather than its last, in px.
    pub between: f64,
    /// How many kashidas are drawn over it.
    pub kashidas: usize,
}

/// The scripts the room is spread over differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writing {
    /// Latin, Korean, Japanese, Chinese and every other script written letter by letter.
    Plain,
    Arabic,
    Hebrew,
    /// Thai, Devanagari and the other scripts whose letters are shaped into syllables.
    Syllables,
}

impl Writing {
    /// The script `ch` is a letter, a digit or a mark of; `None` for a character every script
    /// writes.
    fn of(ch: char) -> Option<Self> {
        match classify_script(u32::from(ch)) {
            Script::Arabic => Some(Self::Arabic),
            Script::Hebrew => Some(Self::Hebrew),
            script if script.is_complex() => Some(Self::Syllables),
            _ if ch.is_alphabetic() || is_cjk_codepoint(u32::from(ch)) => Some(Self::Plain),
            _ => None,
        }
    }
}

/// Whether a glyph that advances `advance` px, of a cluster starting with `ch`, is a letter where a
/// line opens letter by letter under `thaiDist`: one that advances is, and in Devanagari and the
/// scripts written as it is so is a mark that does not. A Thai or a Hebrew mark goes with its
/// letter.
pub(super) fn is_letter(ch: char, advance: f64) -> bool {
    advance > 0.0
        || Writing::of(ch) == Some(Writing::Syllables)
            && classify_script(u32::from(ch)) != Script::Thai
}

/// What each of `clusters`, a line `room` px short of its column, takes of the room under
/// `alignment` in a paragraph read right to left or not (`rtl`); `None` where nothing of it opens.
pub(super) fn spread(
    alignment: ParagraphAlignment,
    clusters: &[Cluster],
    room: f64,
    rtl: bool,
) -> Option<Vec<Opening>> {
    let words = words(clusters);
    if room <= 0.0 || words.is_empty() {
        return None;
    }
    match alignment {
        ParagraphAlignment::Dist => {
            over_letters(clusters, words, room, |i| !shaped_beside(clusters, i))
        }
        ParagraphAlignment::Just => over_letters(clusters, words, room, |i| {
            let among_east_asian = [i, i + 1]
                .iter()
                .any(|&at| clusters.get(at).is_some_and(|c| c.east_asian));
            among_east_asian && !shaped_beside(clusters, i)
        }),
        ParagraphAlignment::JustLow | ParagraphAlignment::ThaiDist => {
            let writings = writings(clusters, rtl);
            over_words(clusters, words.clone(), &writings, room).or_else(|| {
                (alignment == ParagraphAlignment::ThaiDist)
                    .then(|| over_syllables(clusters, words, &writings, room))
                    .flatten()
            })
        }
        ParagraphAlignment::L | ParagraphAlignment::Ctr | ParagraphAlignment::R => None,
    }
}

/// The clusters that can open: from the first word of the line on, its last cluster left out.
fn words(clusters: &[Cluster]) -> Range<usize> {
    let first = clusters
        .iter()
        .position(|c| !c.is_space())
        .unwrap_or(clusters.len());
    first..clusters.len().saturating_sub(1).max(first)
}

/// Whether cluster `i` is a letter of a script that is shaped, or the letter after it, over the
/// spaces between them, is.
fn shaped_beside(clusters: &[Cluster], i: usize) -> bool {
    let shaped = |c: &Cluster| {
        matches!(
            c.writing(),
            Some(Writing::Arabic | Writing::Hebrew | Writing::Syllables)
        )
    };
    let next = clusters.iter().skip(i + 1).find(|c| !c.is_space());
    clusters.get(i).is_some_and(shaped) || next.is_some_and(shaped)
}

/// The room spread as `just` and `dist` do: every space widened to half its run's size first, then
/// one share for every cluster of `words` that opens, the spaces and what `opens` says.
///
/// Where the room is too small for the first step the spaces alone take it, each as much under
/// half its run's size as the others and none narrower than it is; what that puts on the line
/// beyond the room is taken back from its letters alike.
fn over_letters(
    clusters: &[Cluster],
    words: Range<usize>,
    room: f64,
    opens: impl Fn(usize) -> bool,
) -> Option<Vec<Opening>> {
    let half = |c: &Cluster| (c.em * SPACE_EM).max(c.width);
    let (spaces, letters): (Vec<usize>, Vec<usize>) = words.partition(|&i| clusters[i].is_space());
    let opening: Vec<usize> = letters.iter().copied().filter(|&i| opens(i)).collect();
    if spaces.is_empty() && opening.is_empty() {
        return None;
    }
    let mut out = vec![Opening::default(); clusters.len()];
    let halves: f64 = spaces
        .iter()
        .map(|&i| half(&clusters[i]) - clusters[i].width)
        .sum();
    let left = room - halves;
    if left >= 0.0 {
        let share = left / (spaces.len() + opening.len()) as f64;
        for &i in &spaces {
            out[i].after = half(&clusters[i]) - clusters[i].width + share;
        }
        for &i in &opening {
            out[i].after = share;
        }
        return Some(out);
    }
    let share = left / spaces.len() as f64;
    let mut taken = 0.0;
    for &i in &spaces {
        out[i].after = (half(&clusters[i]) + share - clusters[i].width).max(0.0);
        taken += out[i].after;
    }
    if taken > room && !letters.is_empty() {
        let back = (taken - room) / letters.len() as f64;
        for &i in &letters {
            out[i].after = -back;
        }
    }
    Some(out)
}

/// The script each cluster stands among: its own, or for a character every script writes that of
/// the letter before it. The space between two scripts goes with the letter after it in a
/// paragraph read right to left.
fn writings(clusters: &[Cluster], rtl: bool) -> Vec<Writing> {
    let mut among = Writing::Plain;
    let mut out: Vec<Writing> = clusters
        .iter()
        .map(|c| {
            among = c.writing().unwrap_or(among);
            among
        })
        .collect();
    if rtl {
        let mut after = None;
        for i in (0..clusters.len()).rev() {
            if clusters[i].is_space() {
                out[i] = after.unwrap_or(out[i]);
            } else {
                after = Some(out[i]);
            }
        }
    }
    out
}

/// The room spread as `justLow` does: over the spaces among words that are not shaped, and one
/// joint of each Arabic word, in proportion to the widths of a space and of a kashida.
///
/// Where the room does not hold a kashida for every word and as much again for every space, the
/// words take one kashida each from the last of the line on, as many as fit, and the spaces share
/// what is left.
fn over_words(
    clusters: &[Cluster],
    words: Range<usize>,
    writings: &[Writing],
    room: f64,
) -> Option<Vec<Opening>> {
    // U+00A0 stays as wide as it is.
    let spaces = |among: Writing| -> Vec<usize> {
        words
            .clone()
            .filter(|&i| clusters[i].ch == Some(' ') && writings[i] == among)
            .collect()
    };
    let (plain, arabic) = (spaces(Writing::Plain), spaces(Writing::Arabic));
    let joints = joints_of_words(clusters, words.clone());
    let kashidas: f64 = joints.iter().map(|(_, kashida)| kashida).sum();
    let wide = kashidas + plain.iter().map(|&i| clusters[i].width).sum::<f64>();
    let mut out = vec![Opening::default(); clusters.len()];
    if wide > 0.0 && (joints.is_empty() || room >= wide) {
        let each = room / wide;
        for &i in &plain {
            out[i].after = clusters[i].width * each;
        }
        for &(i, kashida) in &joints {
            out[i] = Opening {
                after: kashida * each,
                kashidas: each.round() as usize,
                ..Opening::default()
            };
        }
        return Some(out);
    }
    let mut left = room;
    for &(i, kashida) in joints.iter().rev() {
        if kashida > left {
            break;
        }
        out[i] = Opening {
            after: kashida,
            kashidas: 1,
            ..Opening::default()
        };
        left -= kashida;
    }
    let between: Vec<usize> = plain.into_iter().chain(arabic).collect();
    for &i in &between {
        out[i].after = left / between.len() as f64;
    }
    (!between.is_empty() || left < room).then_some(out)
}

/// The cluster before the joint each Arabic word of `words` is drawn out at, and how wide a
/// kashida is there.
fn joints_of_words(clusters: &[Cluster], words: Range<usize>) -> Vec<(usize, f64)> {
    let mut out = Vec::new();
    let mut best: Option<(Joint, usize, f64)> = None;
    for i in words.start..clusters.len() {
        if clusters[i].is_space() {
            out.extend(best.take().map(|(_, at, kashida)| (at, kashida)));
            continue;
        }
        if i == words.start {
            continue;
        }
        if let (Some(joint), Some(kashida)) = (clusters[i].joint, clusters[i - 1].kashida)
            && best.is_none_or(|(held, ..)| joint <= held)
        {
            best = Some((joint, i - 1, kashida));
        }
    }
    out.extend(best.map(|(_, at, kashida)| (at, kashida)));
    out
}

/// The room spread evenly over the letters of the scripts shaped into syllables ([`is_letter`]) and
/// of Hebrew, a kashida drawn after each letter of which, before a space or a mark too. The last
/// letter of the line opens nowhere, as many as its cluster holds.
fn over_syllables(
    clusters: &[Cluster],
    words: Range<usize>,
    writings: &[Writing],
    room: f64,
) -> Option<Vec<Opening>> {
    let last = words.end;
    let opening: Vec<(usize, usize)> = (words.start..=last)
        .filter(|&i| matches!(writings[i], Writing::Syllables | Writing::Hebrew))
        .map(|i| (i, clusters[i].letters - usize::from(i == last)))
        .filter(|&(_, letters)| letters > 0)
        .collect();
    if opening.is_empty() {
        return None;
    }
    let letters: usize = opening.iter().map(|(_, letters)| letters).sum();
    let share = room / letters as f64;
    let mut out = vec![Opening::default(); clusters.len()];
    for (i, letters) in opening {
        let hebrew = clusters[i].writing() == Some(Writing::Hebrew);
        out[i] = Opening {
            after: share * letters as f64,
            between: share,
            kashidas: usize::from(hebrew && clusters[i].kashida.is_some()),
        };
    }
    Some(out)
}

#[cfg(test)]
mod tests;
