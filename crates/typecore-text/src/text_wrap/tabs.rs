//! Tab stops, decimal alignment and the widths a line's tokens take.

use super::*;
use crate::decimal::{is_decimal_separator, is_digit_grouping};

/// A paragraph's tab stops in px from the inset, in order, and the
/// spacing of the default stops that follow them.
///
/// A right-to-left paragraph measures its stops from the right inset
/// and lays its line from the right, so every distance here runs from
/// the line's start edge. Its stated stops keep their physical sides:
/// the text after a left stop has its left edge on the stop and the
/// text after a right stop its right edge, which in a right-to-left line
/// are the far and the near side. A default stop takes the text's near
/// (right) edge, as it takes the left edge in a left-to-right line, and
/// a decimal stop puts the left edge of the separator on it. Measured in
/// `PowerPoint` 16 on `AB<tab>CD` at 18 pt in a right-aligned `rtl="1"`
/// paragraph, saved as PDF: a left stop 72 pt in put `CD` at 72 to 46 pt
/// from the right edge, a right stop at 98 to 72, a centred one at 85 to
/// 59, a default stop of 36 pt `CD`'s right edge at 36, and a decimal
/// stop the dot of `1.5` at 72.
pub(crate) struct TabRuler {
    pub(super) stops: Vec<(f64, TabStopAlignment)>,
    pub(super) default_spacing: f64,
    pub(super) rtl: bool,
}

/// Where the text after a tab sits against its stop, along the line's
/// direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabPlacement {
    /// The text's near edge, the one the line starts from, is on the stop.
    Near,
    /// The text's far edge is on the stop.
    Far,
    /// The text is centred on the stop.
    Centre,
    /// The left edge of the text's decimal separator is on the stop, or the
    /// end of its first number ([`before_decimal`]), or, with neither, the
    /// text's right edge.
    Decimal,
}

impl TabRuler {
    /// `PowerPoint`'s default stop spacing where nothing names one: an
    /// inch.
    pub(super) const DEFAULT_SPACING_PX: f64 = 96.0;

    pub(crate) fn new(props: &ParagraphProperties) -> Self {
        let mut stops: Vec<(f64, TabStopAlignment)> = props
            .tab_stops
            .iter()
            .map(|stop| (stop.position.to_pixels(), stop.alignment))
            .collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let default_spacing = props
            .default_tab_size
            .map(Emu::to_pixels)
            .filter(|px| *px > 0.0)
            .unwrap_or(Self::DEFAULT_SPACING_PX);
        Self {
            stops,
            default_spacing,
            rtl: props.rtl,
        }
    }

    /// How far a tab standing at `pos` moves the pen while its line is
    /// still filling. A stop taking the text's near edge has its advance
    /// known where the tab stands; the other placements depend on what
    /// follows, so they take no room until [`settle_tabs`] settles them.
    pub(super) fn provisional_advance(&self, pos: f64) -> f64 {
        match self.next_stop(pos) {
            (stop, TabPlacement::Near) => stop - pos,
            _ => 0.0,
        }
    }

    /// The first stop past `pos`: a stated one where one lies further
    /// on, else the next default stop, which takes the text's near edge.
    pub(super) fn next_stop(&self, pos: f64) -> (f64, TabPlacement) {
        const EPSILON: f64 = 0.01;
        if let Some((at, alignment)) = self.stops.iter().find(|(at, _)| *at > pos + EPSILON) {
            let placement = match (alignment, self.rtl) {
                (TabStopAlignment::L, false) | (TabStopAlignment::R, true) => TabPlacement::Near,
                (TabStopAlignment::R, false) | (TabStopAlignment::L, true) => TabPlacement::Far,
                (TabStopAlignment::Ctr, _) => TabPlacement::Centre,
                (TabStopAlignment::Dec, _) => TabPlacement::Decimal,
            };
            return (*at, placement);
        }
        let steps = ((pos + EPSILON) / self.default_spacing).floor() + 1.0;
        (steps * self.default_spacing, TabPlacement::Near)
    }
}

/// Settles every tab among `pieces`, a line that starts at `start` and ends
/// no further than `end`, and answers where the pen stands behind them.
///
/// A right stop ends the text after the tab at the stop, a centred one
/// centres it there, and a decimal one puts the text's decimal separator on
/// it ([`before_decimal`]); the text after a tab runs to the next tab, or to
/// the line's end without the spaces that end it there. `goes_on` says that
/// another tab follows the pieces. Text that a stop would carry past the
/// line's end stands with its end there, and a tab never moves the pen back.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-ends`,
/// 210 pt wide): `two three` behind a right or a centred stop at 230 pt ended
/// at 210, and `two three four five six seven` behind a centred one at 150 pt
/// ended there too.
pub(super) fn settle_tabs(
    pieces: &mut [Piece<'_>],
    runs: &[TextRun],
    (start, end): (f64, f64),
    goes_on: bool,
    ruler: &TabRuler,
    part_width: &PartWidth<'_>,
) -> f64 {
    let mut pos = start;
    for i in 0..pieces.len() {
        if is_tab(pieces[i].token) {
            let (stop, placement) = ruler.next_stop(pos);
            let run = &pieces[i + 1..];
            let run = &run[..run
                .iter()
                .position(|p| is_tab(p.token))
                .unwrap_or(run.len())];
            let reaches_end = !goes_on && i + 1 + run.len() == pieces.len();
            let kept = if reaches_end {
                run.iter()
                    .rposition(|p| !is_space(p.token))
                    .map_or(0, |last| last + 1)
            } else {
                run.len()
            };
            let run = &run[..kept];
            let follow: f64 = run.iter().map(|p| p.width).sum();
            pieces[i].width = match placement {
                TabPlacement::Near => stop - pos,
                TabPlacement::Centre => ((stop - follow / 2.0).min(end - follow) - pos).max(0.0),
                TabPlacement::Far => (stop.min(end) - pos - follow).max(0.0),
                TabPlacement::Decimal => {
                    let before = before_decimal(run, runs, part_width).unwrap_or(follow);
                    // A number reads left to right in either direction,
                    // so in a right-to-left line the part before the
                    // separator lies on the far side of the stop.
                    let near = if ruler.rtl { follow - before } else { before };
                    ((stop - near).min(end - follow) - pos).max(0.0)
                }
            };
        }
        pos += pieces[i].width;
    }
    pos
}

/// The width of `text` set in `run`'s properties, measured as a token of
/// the run is.
pub(super) fn text_width(
    run: &TextRun,
    text: &str,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let font_size = effective_font_size(&run.properties, default_font_size, font_scale);
    let style = style_of(&run.properties);
    let chain = chain_for_run(&run.properties);
    tracked_run_width(
        measurer,
        text,
        font_size,
        style,
        &run.properties,
        chain.as_deref(),
    )
}

/// How wide the text of `line` is up to what a decimal stop aligns on: its
/// first decimal separator, or the end of its first number where that comes
/// before one; `None` where it holds neither or its first number ends it. A
/// number is digits with the signs that set its thousands apart between them.
/// Each character is judged in the language of its own run, as `PowerPoint`
/// does: `1` in an `en-US` run followed by `,5` in a `de-DE` one aligns on the
/// comma.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-ends`,
/// `decimal-stops`): `$1,234 two`, `12% two`, `12:30` and `5 5 5.5` stood with
/// the end of `1,234`, `12`, `12` and the first `5` on the stop, `.5`, `12.`,
/// `one. two` and `a.b.c` with their first dot, and a text with no digit and
/// no separator with its end.
pub(super) fn before_decimal(
    line: &[Piece<'_>],
    runs: &[TextRun],
    part_width: &PartWidth<'_>,
) -> Option<f64> {
    let language = |piece: &Piece<'_>| {
        runs.get(piece.token.run_index)
            .and_then(|run| run.properties.lang.as_deref())
    };
    let digit_opens = |rest: &str, at: usize| {
        let mut pieces = line[at + 1..].iter().map(|p| (p.token.atomic, p.text));
        let next = rest.chars().next().or_else(|| {
            let (atomic, text) = pieces.next()?;
            text.chars().next().filter(|_| !atomic)
        });
        next.is_some_and(|ch| ch.is_ascii_digit())
    };
    let mut width = 0.0;
    let mut in_number = false;
    for (index, piece) in line.iter().enumerate() {
        if piece.token.atomic {
            if in_number {
                return Some(width);
            }
        } else {
            let lang = language(piece);
            for (at, ch) in piece.text.char_indices() {
                let grouped = in_number
                    && is_digit_grouping(ch, lang)
                    && digit_opens(&piece.text[at + ch.len_utf8()..], index);
                if ch.is_ascii_digit() {
                    in_number = true;
                } else if is_decimal_separator(ch, lang) || (in_number && !grouped) {
                    return Some(width + part_width(piece.token, &piece.text[..at]));
                }
            }
        }
        width += piece.width;
    }
    None
}

/// Whether `text` is one closing punctuation mark that hangs past the
/// end of a line in a run whose East Asian language is `language`
/// ([`EastAsianBreaking::hangs`]).
pub(super) fn hangs(text: &str, language: Option<&str>) -> bool {
    let mut chars = text.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return false;
    };
    EastAsianBreaking::of_language(language).hangs(ch)
}

/// Whether `token` ends in a mark that hangs past the column
/// ([`EastAsianBreaking::hangs`]) while the rest of it fits in `room`.
/// A token that is the mark alone hangs only after something on its line.
pub(super) fn hangs_at_end(
    token: &Token,
    room: f64,
    line_has_text: bool,
    language: Option<&str>,
    part_width: &PartWidth<'_>,
) -> bool {
    let Some((at, mark)) = token.text.char_indices().next_back() else {
        return false;
    };
    if token.atomic || !EastAsianBreaking::of_language(language).hangs(mark) {
        return false;
    }
    if at == 0 {
        return line_has_text;
    }
    part_width(token, &token.text[..at]) <= room
}

/// Whether `ch` stands past the end of a line and takes no room there, the
/// line breaking behind it: a space, an en space, an em space and an
/// ideographic space. Every other space is as wide at a line's end as inside
/// it, and no line breaks at one; a tab takes the room to its stop.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-breaks`,
/// `break-marks` and `line-tails`): one and two of each behind a word at the end
/// of its paragraph, before a break and where the line wraps, in lines aligned to
/// the right and centred.
pub(crate) fn hangs_past_line(ch: char) -> bool {
    matches!(ch, ' ' | '\u{2002}' | '\u{2003}' | '\u{3000}')
}

/// Whether `cp` is white space a line breaks at: a space that hangs past its
/// line ([`hangs_past_line`]), a tab, a line break or a carriage return.
pub(super) fn is_whitespace(cp: u32) -> bool {
    matches!(cp, 0x09 | 0x0A | 0x0D) || char::from_u32(cp).is_some_and(hangs_past_line)
}

pub(super) fn is_space_only(text: &str) -> bool {
    text.chars().all(|c| is_whitespace(c as u32))
}

/// Whether `token` is spaces that hang past the end of a line: not a tab, not
/// a forced break and not a run that measures itself.
pub(super) fn is_space(token: &Token) -> bool {
    !token.atomic && !token.force_break && !is_tab(token) && is_space_only(&token.text)
}
