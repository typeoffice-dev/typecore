//! Tokens a paragraph's runs break into: words, spaces, tabs, atomic runs and forced breaks.

use super::*;

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug)]
pub(super) struct Token {
    pub(super) text: String,
    pub(super) run_index: usize,
    pub(super) width: f64,
    pub(super) breakable: bool,
    pub(super) force_break: bool,
    /// A line may not open with this token: a kinsoku rule binds it to
    /// what precedes it (see [`slideglance_font::kinsoku`]), or no break
    /// opportunity lies before it ([`glued_at`]). Set by
    /// [`mark_no_break_before`] once the whole token list is known, and read by
    /// [`honour_kinsoku`] at every break point.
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
            && self.breakable == other.breakable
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
        breakable: true,
        force_break: true,
        no_break_before: false,
        atomic: false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FragmentKind {
    Latin,
    Cjk,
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
    runs: &[slideglance_font::text_model::TextRun],
    breaks: WordBreaks,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
    pieces: Option<&dyn FragmentPieces>,
) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut is_first = true;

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
                // The token is not itself a break point, only something
                // a break may fall before, so whitespace pushed down
                // with it belongs to the line it came from.
                breakable: false,
                force_break: false,
                no_break_before: false,
                atomic: true,
            });
            is_first = false;
            continue;
        }

        if run.text.is_empty() {
            continue;
        }

        if run.text.contains('\n') {
            for (pi, part) in run.text.split('\n').enumerate() {
                if pi > 0 {
                    tokens.push(force_break_token(run_index));
                    is_first = false;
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
                    &mut is_first,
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
            &mut is_first,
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
    run: &slideglance_font::text_model::TextRun,
    run_index: usize,
    breaks: WordBreaks,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain_for_run: &dyn Fn(&RunProperties) -> Option<String>,
    pieces: Option<&dyn FragmentPieces>,
    tokens: &mut Vec<Token>,
    is_first: &mut bool,
) {
    let font_size = effective_font_size(&run.properties, default_font_size, font_scale);
    let style = FontStyle {
        bold: run.properties.bold.unwrap_or(false),
        italic: run.properties.italic.unwrap_or(false),
    };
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
    // A paragraph that may break inside a word (`latinLnBrk`) offers a
    // break before every character of it: each grapheme is a token of its
    // own, as each ideograph is. Each takes its step within the word as
    // the word is drawn, so a kerned pair keeps its kerning in the line's
    // length: PowerPoint set `resize to the text in` (tdf160487, Calibri
    // 24 pt, kerned from 12 pt) in a column its unkerned width overran.
    let mut fragments_with_widths: Vec<(String, bool, f64)> = Vec::new();
    for (fragment, breakable) in fragments {
        let latin = !fragment
            .chars()
            .any(|c| slideglance_font::is_cjk_codepoint(u32::from(c)));
        let by_grapheme = !(!breaks.inside_latin_words
            || is_space_only(&fragment)
            || (latin && latin_words_whole));
        let mut measured = || -> Vec<(String, f64)> {
            if !by_grapheme {
                return vec![(fragment.clone(), measure(&fragment))];
            }
            grapheme_steps(&fragment, &measure, |word| {
                clamped_char_advances(measurer, word, font_size, style, &run.properties, chain_ref)
                    .unwrap_or_else(|| {
                        measurer
                            .measure_run_advances(
                                word,
                                font_size,
                                style,
                                &run.properties,
                                chain_ref,
                            )
                            .into_iter()
                            .zip(word.chars())
                            .map(|(advance, ch)| {
                                advance + tracking_px(ch.encode_utf8(&mut [0; 4]), &run.properties)
                            })
                            .collect()
                    })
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
        for (i, (piece, width)) in steps.into_iter().enumerate() {
            fragments_with_widths.push((piece, breakable || i > 0, width));
        }
    }
    for (fragment, breakable, width) in fragments_with_widths {
        tokens.push(Token {
            text: fragment,
            run_index,
            width,
            breakable: !*is_first && breakable,
            force_break: false,
            no_break_before: false,
            atomic: false,
        });
        *is_first = false;
    }
}

/// `word`'s graphemes, each with its step as the whole word is drawn: the
/// per-character advances `advances` answers for the word, summed over
/// each grapheme's characters. Where `advances` does not answer one entry
/// per character, each grapheme is measured alone by `measure`.
pub(super) fn grapheme_steps(
    word: &str,
    measure: &dyn Fn(&str) -> f64,
    advances: impl FnOnce(&str) -> Vec<f64>,
) -> Vec<(String, f64)> {
    let per_char = advances(word);
    if per_char.len() != word.chars().count() {
        return word
            .graphemes(true)
            .map(|g| (g.to_string(), measure(g)))
            .collect();
    }
    let mut steps = per_char.into_iter();
    word.graphemes(true)
        .map(|g| {
            let width = steps.by_ref().take(g.chars().count()).sum();
            (g.to_string(), width)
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

/// Splits `text` into fragments + their per-fragment `breakable` flag.
///
/// - Whitespace runs become a `Space` fragment.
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
pub(super) fn split_text_into_fragments(text: &str) -> Vec<(String, bool)> {
    split_text_into_fragments_in(text, false)
}

/// [`split_text_into_fragments`], with every non-whitespace character a
/// word character when `words_whole`, as a Korean run sets its text: no
/// ideograph, kana, Hangul or mark then stands as a fragment of its own.
pub(super) fn split_text_into_fragments_in(text: &str, words_whole: bool) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut current = String::new();
    let mut current_kind: Option<FragmentKind> = None;

    for ch in text.chars() {
        let cp = ch as u32;
        if ch == '\t' {
            // A tab is a token of its own: its advance is the distance to
            // a stop, which no neighbouring space shares.
            if !current.is_empty() {
                let breakable =
                    matches!(current_kind, Some(FragmentKind::Cjk | FragmentKind::Space));
                out.push((std::mem::take(&mut current), breakable));
            }
            out.push(("\t".to_owned(), true));
            current_kind = Some(FragmentKind::Space);
        } else if is_whitespace(cp) {
            if !current.is_empty() && current_kind != Some(FragmentKind::Space) {
                let breakable = matches!(current_kind, Some(FragmentKind::Cjk));
                out.push((std::mem::take(&mut current), breakable));
            }
            current_kind = Some(FragmentKind::Space);
            current.push(ch);
        } else if breaks_like_ideograph(cp) && !words_whole {
            if !current.is_empty() {
                let breakable =
                    matches!(current_kind, Some(FragmentKind::Cjk | FragmentKind::Space));
                out.push((std::mem::take(&mut current), breakable));
            }
            // Each CJK code point is its own breakable fragment.
            out.push((ch.to_string(), true));
            current_kind = Some(FragmentKind::Cjk);
            current.clear();
        } else {
            // Latin and other non-CJK non-whitespace, and every character
            // of a Korean run, which sets its words whole.
            if !current.is_empty() && current_kind != Some(FragmentKind::Latin) {
                let breakable = matches!(current_kind, Some(FragmentKind::Space));
                out.push((std::mem::take(&mut current), breakable));
            }
            current_kind = Some(FragmentKind::Latin);
            current.push(ch);
        }
    }

    if !current.is_empty() {
        let breakable = matches!(current_kind, Some(FragmentKind::Space | FragmentKind::Cjk));
        out.push((current, breakable));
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
