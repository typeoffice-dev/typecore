//! Tab stops, decimal alignment and the widths a line's tokens take.

use super::*;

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
    /// The left edge of the text's decimal separator is on the stop, or,
    /// with no separator, the text's right edge.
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
    /// follows, so they take no room until [`finish_line`] settles them.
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

/// Settles every tab of a finished line at its stop and returns the
/// line's segments. A right stop ends the text after it at the stop, a
/// centred one centres it there, and a decimal one puts the left edge
/// of the text's first decimal separator on it, or ends the text there
/// when it holds none; the text after a tab runs to the next tab or the
/// line's end, without the spaces a break left there. `prefix_width`
/// measures the part of a token before its separator.
pub(super) fn finish_line(
    line: &mut [Token],
    runs: &[slideglance_font::text_model::TextRun],
    line_start: f64,
    ruler: &TabRuler,
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> Vec<LineSegment> {
    let mut pos = line_start;
    for i in 0..line.len() {
        if is_tab(&line[i]) {
            let (stop, placement) = ruler.next_stop(pos);
            let run: Vec<&Token> = line[i + 1..].iter().take_while(|t| !is_tab(t)).collect();
            let reaches_end = i + 1 + run.len() == line.len();
            let kept = if reaches_end {
                run.iter()
                    .rposition(|t| t.atomic || !is_space_only(&t.text))
                    .map_or(0, |last| last + 1)
            } else {
                run.len()
            };
            let follow: f64 = run[..kept].iter().map(|t| t.width).sum();
            line[i].width = match placement {
                TabPlacement::Near => stop - pos,
                TabPlacement::Centre => (stop - pos - follow / 2.0).max(0.0),
                TabPlacement::Far => (stop - pos - follow).max(0.0),
                TabPlacement::Decimal => {
                    let before = before_decimal_separator(&run[..kept], runs, prefix_width)
                        .unwrap_or(follow);
                    // A number reads left to right in either direction,
                    // so in a right-to-left line the part before the
                    // separator lies on the far side of the stop.
                    let near = if ruler.rtl { follow - before } else { before };
                    (stop - pos - near).max(0.0)
                }
            };
        }
        pos += line[i].width;
    }
    line_segments(line, runs)
}

/// The width of `text` set in `run`'s properties, measured as a token of
/// the run is.
pub(super) fn text_width(
    run: &slideglance_font::text_model::TextRun,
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
    let style = FontStyle {
        bold: run.properties.bold.unwrap_or(false),
        italic: run.properties.italic.unwrap_or(false),
    };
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

/// The width of the text in `run` before its first decimal separator, or
/// `None` when it holds none. Each character is judged in the language
/// of its own run, as `PowerPoint` does: `1` in an `en-US` run followed
/// by `,5` in a `de-DE` one aligns on the comma.
pub(super) fn before_decimal_separator(
    run: &[&Token],
    runs: &[slideglance_font::text_model::TextRun],
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> Option<f64> {
    let mut width = 0.0;
    for token in run {
        if !token.atomic {
            let lang = runs
                .get(token.run_index)
                .and_then(|r| r.properties.lang.as_deref());
            if let Some((at, _)) = token
                .text
                .char_indices()
                .find(|(_, ch)| crate::decimal::is_decimal_separator(*ch, lang))
            {
                return Some(width + prefix_width(token, &token.text[..at]));
            }
        }
        width += token.width;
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
    prefix_width: &dyn Fn(&Token, &str) -> f64,
) -> bool {
    let Some((at, mark)) = token.text.char_indices().next_back() else {
        return false;
    };
    if !EastAsianBreaking::of_language(language).hangs(mark) {
        return false;
    }
    if at == 0 {
        return line_has_text;
    }
    let rest = &token.text[..at];
    !is_space_only(rest) && prefix_width(token, rest) <= room
}

pub(super) fn is_whitespace(cp: u32) -> bool {
    matches!(cp, 0x20 | 0x09 | 0x0A | 0x0D)
}

pub(super) fn is_space_only(text: &str) -> bool {
    text.chars().all(|c| is_whitespace(c as u32))
}
