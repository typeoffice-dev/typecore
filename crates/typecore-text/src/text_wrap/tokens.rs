//! Tokens a paragraph's runs break into: words, spaces, tabs, atomic runs and forced breaks.

use super::*;

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug)]
pub(super) struct Token {
    pub(super) text: String,
    pub(super) run_index: usize,
    pub(super) width: f64,
    pub(super) force_break: bool,
    /// A line may not open with this token: a kinsoku rule binds it to
    /// what precedes it (see [`typecore_font::kinsoku`]), or no break
    /// opportunity lies before it ([`glued_at`], a tab). Set by
    /// [`mark_no_break_before`] once the whole token list is known, and read
    /// where a line looks for the place it ends at ([`Filler`]).
    pub(super) no_break_before: bool,
    /// The token is a whole run that measures itself, an equation for
    /// one. Its `width` is the box the run answered and not a
    /// measurement of `text`, it is never split by character, and it
    /// keeps its segment even when `text` is empty.
    pub(super) atomic: bool,
}

impl PartialEq for Token {
    /// The same token: its text and run, its width to the bit, and every flag.
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.run_index == other.run_index
            && self.width.to_bits() == other.width.to_bits()
            && self.force_break == other.force_break
            && self.no_break_before == other.no_break_before
            && self.atomic == other.atomic
    }
}

/// The empty token that ends a line where the author broke it.
pub(super) fn force_break_token(run_index: usize) -> Token {
    Token {
        text: String::new(),
        run_index,
        width: 0.0,
        force_break: true,
        no_break_before: false,
        atomic: false,
    }
}

/// What a fragment of more than one character is made of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FragmentKind {
    Word,
    Space,
}

/// Where a paragraph's words may break, as its own properties say.
#[derive(Clone, Copy)]
pub(super) struct WordBreaks {
    /// `latinLnBrk`: a break may fall inside a word, before any of its
    /// characters.
    pub(super) inside_latin_words: bool,
    /// `eaLnBrk="0"`: an unspaced stretch of East Asian text is a word,
    /// set whole as a Korean run sets its 어절, rather than broken
    /// between any two of its characters. ECMA-376 Part 1, 21.1.2.2.7:
    /// the attribute says whether an East Asian word may be broken in
    /// half and wrapped to the next line. It applies to Chinese,
    /// Japanese and Korean text alike (CJK equality); a word wider than
    /// the column is still split by character.
    pub(super) east_asian_words_whole: bool,
}

/// `runs` broken into tokens, each measured; a fragment's pieces come from `pieces` where it
/// holds them ([`FragmentPieces`]).
pub(super) fn tokenize_runs(
    runs: &[TextRun],
    breaks: WordBreaks,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
    pieces: Option<&dyn FragmentPieces>,
) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();

    for (run_index, run) in runs.iter().enumerate() {
        // A run that measures itself is one token, whatever its text
        // says: an equation is drawn as a unit, so the wrap decides
        // where it goes and never where it splits. Its fallback text
        // rides along so a reader that refuses the markup still has the
        // characters to draw.
        if let Some(own) = atomic_box(&run.properties, default_font_size, font_scale, measurer) {
            tokens.push(Token {
                text: run.text.clone(),
                run_index,
                width: own.advance,
                force_break: false,
                no_break_before: false,
                atomic: true,
            });
            continue;
        }

        if run.text.is_empty() {
            continue;
        }

        if run.text.contains('\n') {
            for (pi, part) in run.text.split('\n').enumerate() {
                if pi > 0 {
                    tokens.push(force_break_token(run_index));
                }
                if part.is_empty() {
                    continue;
                }
                tokenize_run_part(
                    part,
                    run,
                    run_index,
                    breaks,
                    default_font_size,
                    font_scale,
                    measurer,
                    chain_for_run,
                    pieces,
                    &mut tokens,
                );
            }
            continue;
        }

        tokenize_run_part(
            &run.text,
            run,
            run_index,
            breaks,
            default_font_size,
            font_scale,
            measurer,
            chain_for_run,
            pieces,
            &mut tokens,
        );
    }

    tokens
}

/// Where a run's fragments are cut into tokens and measured: what
/// [`fragment_pieces`] answers for a fragment of a run.
#[derive(Clone, Copy)]
pub(super) struct PieceSetting<'a> {
    pub(super) props: &'a RunProperties,
    pub(super) font_size: f64,
    /// Whether the fragment is cut into its graphemes, each a token.
    pub(super) by_grapheme: bool,
}

/// A memo of [`fragment_pieces`]: the pieces a fragment of a run is cut into, each with its
/// width, measured once for each setting.
pub(super) trait FragmentPieces {
    fn pieces(
        &self,
        fragment: &str,
        setting: PieceSetting<'_>,
        measure: &mut dyn FnMut() -> Vec<(String, f64)>,
    ) -> Vec<(String, f64)>;
}

#[allow(clippy::too_many_arguments)] // Inline tokenizer scope needs all of these together.
pub(super) fn tokenize_run_part(
    part: &str,
    run: &TextRun,
    run_index: usize,
    breaks: WordBreaks,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
    pieces: Option<&dyn FragmentPieces>,
    tokens: &mut Vec<Token>,
) {
    let font_size = effective_font_size(&run.properties, default_font_size, font_scale);
    let style = style_of(&run.properties);
    let chain = chain_for_run(&run.properties);
    let chain_ref = chain.as_deref();

    // A Korean run breaks between words only: an unspaced stretch of
    // ideographs or kana is a word as a Hangul one is (measured in
    // PowerPoint, see `EastAsianBreaking`). A paragraph stating
    // `eaLnBrk="0"` sets every script's words whole that way.
    let words_whole = breaks.east_asian_words_whole
        || EastAsianBreaking::of_language(east_asian_language(
            run.properties.lang.as_deref(),
            run.properties.alt_lang.as_deref(),
        )) == EastAsianBreaking::Korean;
    let fragments = split_text_into_fragments_in(part, words_whole);
    // A run in an East Asian language keeps its Latin words whole whatever `latinLnBrk`
    // says: PowerPoint 16.113.4 for Mac set `extraordinarily` whole in a Korean paragraph
    // stating `latinLnBrk="1"`, where it broke `doc|umentation` in an English one
    // (`testing/powerpoint-probes/ppt-findings`, `latin-breaks`). CJK equality: every East
    // Asian language alike.
    let latin_words_whole = east_asian_language(
        run.properties.lang.as_deref(),
        run.properties.alt_lang.as_deref(),
    )
    .is_some();
    let measure = |text: &str| {
        tracked_run_width(measurer, text, font_size, style, &run.properties, chain_ref)
    };
    // A word is a token up to each of its hyphens ([`hyphen_parts`]).
    // A paragraph that may break inside a word (`latinLnBrk`) offers a
    // break before every character of it: each grapheme is a token of its
    // own, as each ideograph is. Each takes its step within the word as
    // the word is drawn, so a kerned pair keeps its kerning in the line's
    // length: PowerPoint set `resize to the text in` (tdf160487, Calibri
    // 24 pt, kerned from 12 pt) in a column its unkerned width overran.
    for fragment in fragments {
        let latin = !fragment
            .chars()
            .any(|c| typecore_font::is_cjk_codepoint(u32::from(c)));
        let by_grapheme = !(!breaks.inside_latin_words
            || is_space_only(&fragment)
            || (latin && latin_words_whole));
        let mut measured = || -> Vec<(String, f64)> {
            let units: Vec<&str> = if by_grapheme {
                fragment.graphemes(true).collect()
            } else {
                hyphen_parts(&fragment)
            };
            if units.len() == 1 {
                return vec![(fragment.clone(), measure(&fragment))];
            }
            unit_steps(&fragment, &units, &measure, |word| {
                char_steps(measurer, word, font_size, style, &run.properties, chain_ref)
            })
        };
        let steps = match pieces {
            Some(memo) => memo.pieces(
                &fragment,
                PieceSetting {
                    props: &run.properties,
                    font_size,
                    by_grapheme,
                },
                &mut measured,
            ),
            None => measured(),
        };
        for (text, width) in steps {
            tokens.push(Token {
                text,
                run_index,
                width,
                force_break: false,
                no_break_before: false,
                atomic: false,
            });
        }
    }
}

/// `word` cut after each of the hyphens a line may break after ([`breaks_after`]): a word with
/// none is one part.
pub(super) fn hyphen_parts(word: &str) -> Vec<&str> {
    word.split_inclusive(breaks_after).collect()
}

/// Whether a line may break after `ch` wherever it stands: a hyphen-minus, an en dash, an em
/// dash or a soft hyphen.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-breaks`): a line broke
/// after each of the four in every language, whatever stood on either side, and after no other
/// sign among Latin letters, `/`, U+2010, U+2011, U+2012, U+2015 and U+2212 among them.
pub(super) fn breaks_after(ch: char) -> bool {
    matches!(ch, '-' | '\u{2013}' | '\u{2014}' | SOFT_HYPHEN)
}

/// A hyphen drawn only where a line breaks after it.
pub(crate) const SOFT_HYPHEN: char = '\u{ad}';

/// How far each character of `text`, set in a run of `props`, moves the pen, its tracking
/// included: one entry for each character, never below zero.
pub(super) fn char_steps(
    measurer: &dyn TextMeasurer,
    text: &str,
    font_size: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> Vec<f64> {
    clamped_char_advances(measurer, text, font_size, style, props, chain).unwrap_or_else(|| {
        measurer
            .measure_run_advances(text, font_size, style, props, chain)
            .into_iter()
            .zip(text.chars())
            .map(|(advance, ch)| advance + tracking_px(ch.encode_utf8(&mut [0; 4]), props))
            .collect()
    })
}

/// The `units` that make up `word`, each with its step as the whole word is
/// drawn: the per-character advances `advances` answers for the word, summed
/// over each unit's characters. Where `advances` does not answer one entry
/// per character, each unit is measured alone by `measure`.
pub(super) fn unit_steps(
    word: &str,
    units: &[&str],
    measure: &dyn Fn(&str) -> f64,
    advances: impl FnOnce(&str) -> Vec<f64>,
) -> Vec<(String, f64)> {
    let per_char = advances(word);
    if per_char.len() != word.chars().count() {
        return units
            .iter()
            .map(|unit| ((*unit).to_string(), measure(unit)))
            .collect();
    }
    let mut steps = per_char.into_iter();
    units
        .iter()
        .map(|unit| {
            let width = steps.by_ref().take(unit.chars().count()).sum();
            ((*unit).to_string(), width)
        })
        .collect()
}

pub(super) fn effective_font_size(
    props: &RunProperties,
    default_font_size: f64,
    font_scale: f64,
) -> f64 {
    match props.font_size {
        Some(pt) if pt.0 > 0.0 => pt.0 * font_scale,
        _ => default_font_size,
    }
}

/// Splits `text` into fragments, a line break allowed between any two.
///
/// - Whitespace runs become a `Space` fragment, and a tab one of its own.
/// - Each CJK code point becomes its own fragment.
/// - Latin (and any other non-CJK non-whitespace) runs together as one
///   word fragment.
/// - CJK punctuation is a fragment of its own, beside a Latin word as
///   beside an ideograph: whether a break before or after it is allowed
///   is the kinsoku rules' question, and a mark that may hang must be a
///   fragment to hang. Measured in PowerPoint 16.113 for Mac: a `ja-JP`
///   run hung the `、` of `25 ℃、` past its column, and a run naming no
///   East Asian language opened the next line on it.
#[cfg(test)]
pub(super) fn split_text_into_fragments(text: &str) -> Vec<String> {
    split_text_into_fragments_in(text, false)
}

/// [`split_text_into_fragments`], with every non-whitespace character a
/// word character when `words_whole`, as a Korean run sets its text: no
/// ideograph, kana, Hangul or mark then stands as a fragment of its own.
pub(super) fn split_text_into_fragments_in(text: &str, words_whole: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // The kind of the fragment at the end of `out` while more of its kind may join it.
    let mut open: Option<FragmentKind> = None;
    for ch in text.chars() {
        let cp = ch as u32;
        let kind = if ch == '\t' {
            // A tab's advance is the distance to a stop, which no neighbouring space shares.
            None
        } else if is_whitespace(cp) {
            Some(FragmentKind::Space)
        } else if breaks_like_ideograph(cp) && !words_whole {
            None
        } else {
            // Latin and other non-CJK non-whitespace, and every character
            // of a Korean run, which sets its words whole.
            Some(FragmentKind::Word)
        };
        match out.last_mut() {
            Some(last) if kind.is_some() && kind == open => last.push(ch),
            _ => out.push(ch.to_string()),
        }
        open = kind;
    }
    out
}

/// Whether a line may break before and after `cp`, kinsoku aside, as it may
/// around an ideograph: the wide East Asian characters ([`is_cjk_codepoint`]),
/// the enclosed alphanumerics U+2460-24FF and the CJK compatibility forms
/// U+FE30-FE4F.
///
/// Measured in PowerPoint 16.114 for Mac: `xx aaaa`, `xx 1234` and `日日日日`,
/// then the mark, then `bbbb`, `5678` and `日日日日`, in columns as wide as the
/// text through the mark and before it, under `en-US`, `ja-JP`, `zh-CN` and
/// `zh-TW` (`testing/powerpoint-probes/east-asian-slot`, `breaks` and
/// `kinsoku`). A line ended after and opened on `① ⑴ ⒈ ⓫` and every form of
/// U+FE30-FE4F between Latin letters and digits, where the kinsoku sets let
/// it. The other symbols PowerPoint draws in the East Asian slot (`§ ° ± × ÷
/// ™ ‼ ⁉ ↔ ■ □ ▲ ○ ● ◎ ★ ☆ ♪ ✓ ➡ ⸺ ⺀ ⽇ ⿰ ￠ ￡ ￥ ￨ 🈀`), the vertical
/// forms U+FE10-FE19 and the small forms U+FE50-FE6B joined the word beside
/// them, as a Latin letter does. CJK equality: every East Asian language
/// alike, and a Korean run sets its words whole whatever they hold.
fn breaks_like_ideograph(cp: u32) -> bool {
    is_cjk_codepoint(cp) || (0x2460..=0x24FF).contains(&cp) || (0xFE30..=0xFE4F).contains(&cp)
}

/// Whether `token` is a tab, which the tokenizer always makes a token of
/// its own.
pub(super) fn is_tab(token: &Token) -> bool {
    token.text == "\t"
}
