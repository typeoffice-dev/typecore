//! Where a paragraph's lines start and how much of the column they get:
//! its margins, its first-line indent, and the bullet hung in front of it.
//!
//! This is the one statement of those rules. The renderer draws by it,
//! and [`crate::layout_paragraphs_with`] wraps by it, so the box a layout
//! measures for a paragraph with `marL`, `marR`, `indent` or a bullet is
//! the box the drawing fills.
//!
//! **Which number a paragraph shows.** `PowerPoint` numbers `a:buAutoNum`
//! paragraphs per indent level: consecutive paragraphs at one level with
//! the same scheme and `startAt` count up; a paragraph at that level with
//! another scheme, another start, a character bullet or no bullet ends the
//! sequence; a paragraph at a shallower level ends every deeper sequence,
//! so a sub-list under item 2 starts again at `a.`. An empty paragraph
//! shows no number and neither counts nor interrupts.
//!
//! **Where the text after a bullet starts.** The bullet sits in the hanging
//! indent (`marL + indent`) and the text at `marL`. When the bullet is wider
//! than that indent - a two-digit number, or any number at a large size -
//! `PowerPoint` starts the first line at the bullet's end instead, so the
//! number never runs into its text. Lines after the first return to
//! `marL`. This applies to start-aligned and justified paragraphs; a
//! centred or end-aligned line has no hanging indent to overrun.
//!
//! **A right-to-left paragraph is the mirror image.** `<a:pPr rtl="1">`
//! measures `marL` and `indent` from the right inset, and `marR` narrows
//! the column from the left.

use crate::text_model::{
    AutoNumScheme, BulletType, Paragraph, ParagraphAlignment, ParagraphProperties, RunProperties,
    TextRun,
};
use slideglance_units::{Emu, Pt};

use crate::text_block::PX_PER_PT;
use crate::text_measurer::{FontStyle, TextMeasurer};

/// Format `index` (1-based) for the given auto-numbering scheme.
#[must_use]
pub fn format_auto_num(scheme: AutoNumScheme, index: u32) -> String {
    match scheme {
        AutoNumScheme::ArabicPeriod => format!("{index}."),
        AutoNumScheme::ArabicParenR => format!("{index})"),
        AutoNumScheme::ArabicPlain => format!("{index}"),
        AutoNumScheme::RomanUcPeriod => format!("{}.", to_roman(index)),
        AutoNumScheme::RomanLcPeriod => format!("{}.", to_roman(index).to_lowercase()),
        AutoNumScheme::AlphaUcPeriod => format!("{}.", to_alpha(index)),
        AutoNumScheme::AlphaLcPeriod => format!("{}.", to_alpha(index).to_lowercase()),
        AutoNumScheme::AlphaUcParenR => format!("{})", to_alpha(index)),
        AutoNumScheme::AlphaLcParenR => format!("{})", to_alpha(index).to_lowercase()),
        AutoNumScheme::ArabicParenBoth => format!("({index})"),
        AutoNumScheme::AlphaLcParenBoth => format!("({})", to_alpha(index).to_lowercase()),
        AutoNumScheme::AlphaUcParenBoth => format!("({})", to_alpha(index)),
        AutoNumScheme::RomanLcParenR => format!("{})", to_roman(index).to_lowercase()),
        AutoNumScheme::RomanUcParenR => format!("{})", to_roman(index)),
        AutoNumScheme::RomanLcParenBoth => format!("({})", to_roman(index).to_lowercase()),
        AutoNumScheme::RomanUcParenBoth => format!("({})", to_roman(index)),
        AutoNumScheme::CircleNumDbPlain | AutoNumScheme::CircleNumWdWhitePlain => {
            // Unicode circled digit one (U+2460) covers 1..=20; a larger
            // number falls back to bare digits since OOXML only defines
            // circled glyphs for 1..=20.
            to_circled_num(index, false)
        }
        AutoNumScheme::CircleNumWdBlackPlain => {
            // Black-circle variants: U+2776..U+277F for 1..=10,
            // U+24EB..U+24F4 for 11..=20.
            to_circled_num(index, true)
        }
    }
}

fn to_circled_num(index: u32, black: bool) -> String {
    if index == 0 {
        return String::new();
    }
    let ch = if black {
        match index {
            1..=10 => char::from_u32(0x2775 + index),
            11..=20 => char::from_u32(0x24EB + (index - 11)),
            _ => None,
        }
    } else {
        match index {
            1..=20 => char::from_u32(0x245F + index),
            _ => None,
        }
    };
    ch.map_or_else(|| index.to_string(), |c| c.to_string())
}

fn to_roman(num: u32) -> String {
    const ROMAN: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut result = String::new();
    let mut remaining = num;
    for &(value, symbol) in ROMAN {
        while remaining >= value {
            result.push_str(symbol);
            remaining -= value;
        }
    }
    result
}

fn to_alpha(num: u32) -> String {
    let mut result = String::new();
    let mut remaining = num;
    while remaining > 0 {
        remaining -= 1;
        let ch = char::from(b'A' + u8::try_from(remaining % 26).unwrap_or(0));
        result.insert(0, ch);
        remaining /= 26;
    }
    result
}

/// Returns true if `props` describes a paragraph with an active bullet:
/// a character, an auto-number or a picture, but not `<a:buNone/>`.
#[must_use]
pub fn has_visible_bullet(props: &ParagraphProperties) -> bool {
    matches!(
        props.bullet,
        Some(BulletType::Char { .. } | BulletType::AutoNum { .. } | BulletType::Picture { .. })
    )
}

/// Whether a run puts something on the slide: text to draw, or an
/// equation to typeset. A run standing in for an equation may carry an
/// empty `mc:Fallback`, and it still draws.
#[must_use]
pub fn run_draws_something(run: &TextRun) -> bool {
    !run.text.is_empty()
        || run
            .properties
            .math
            .as_deref()
            .is_some_and(|markup| !markup.trim().is_empty())
}

/// Whether any run of `para` puts something on the slide.
#[must_use]
pub fn paragraph_has_text(para: &Paragraph) -> bool {
    para.runs.iter().any(run_draws_something)
}

/// The run a bullet follows when it names no font, colour or size of its
/// own: the paragraph's first run that draws.
#[must_use]
pub fn first_text_run(para: &Paragraph) -> Option<&TextRun> {
    para.runs.iter().find(|run| run_draws_something(run))
}

/// One running auto-number sequence at one indent level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sequence {
    scheme: AutoNumScheme,
    start_at: u32,
    count: u32,
}

/// The auto-number sequences open while one text body is laid out, by
/// indent level.
#[derive(Debug, Default)]
pub struct AutoNumCounters {
    levels: Vec<Option<Sequence>>,
}

impl AutoNumCounters {
    /// Counters for a fresh text body: no sequence open at any level.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The bullet text of the next paragraph, advancing the sequences.
    ///
    /// Call once per paragraph, in order, including paragraphs with no
    /// bullet: those are what end a sequence. `has_text` is whether any
    /// run of the paragraph draws; an empty paragraph draws no bullet
    /// and leaves every sequence as it was.
    pub fn next_bullet(&mut self, props: &ParagraphProperties, has_text: bool) -> Option<String> {
        if !has_text {
            return None;
        }
        let level = usize::from(props.level);
        if self.levels.len() <= level {
            self.levels.resize(level + 1, None);
        }
        // A paragraph at this level closes every deeper sequence.
        for deeper in self.levels.iter_mut().skip(level + 1) {
            *deeper = None;
        }
        let bullet = props.bullet.as_ref().filter(|_| has_visible_bullet(props));
        match bullet {
            Some(BulletType::AutoNum { scheme, start_at }) => {
                let count = match self.levels[level] {
                    Some(open) if open.scheme == *scheme && open.start_at == *start_at => {
                        open.count + 1
                    }
                    _ => 1,
                };
                self.levels[level] = Some(Sequence {
                    scheme: *scheme,
                    start_at: *start_at,
                    count,
                });
                Some(format_auto_num(*scheme, start_at + count - 1))
            }
            Some(BulletType::Char { char }) => {
                self.levels[level] = None;
                Some(char.clone())
            }
            // A picture bullet has no glyph: it is drawn as an image beside
            // the line, so it answers no text, and the numbering restarts
            // as it does for any unnumbered paragraph.
            Some(BulletType::None | BulletType::Picture { .. }) | None => {
                self.levels[level] = None;
                None
            }
        }
    }
}

/// The bullet's size in points, for text drawn at `text_font_size_pt`.
///
/// `<a:buSzPts>` states the size outright and `<a:buSzPct>` states it as a
/// share of the text's; the absolute form wins where both arrive. A
/// paragraph carrying neither draws its bullet at the text's own size.
#[must_use]
pub fn bullet_font_size_pt(props: &ParagraphProperties, text_font_size_pt: f64) -> f64 {
    if let Some(points) = props.bullet_size_points {
        return points.raw();
    }
    props.bullet_size_pct.map_or(text_font_size_pt, |pct| {
        text_font_size_pt * (pct / 100_000.0)
    })
}

/// The side of a picture bullet's square against the bullet's size.
///
/// `PowerPoint` draws a `<a:buBlip>` as a square 12.5 pt on a side beside
/// 18 pt text and 25 pt beside 36 pt, and scales it with `buSzPct` from
/// there: the bullet's size over 1.44, whatever the face.
pub const PICTURE_BULLET_SCALE: f64 = 1.0 / 1.44;

/// The side of the square a picture bullet of `props` draws in, in px,
/// for text drawn at `text_font_size_pt`; `None` for every other kind of
/// bullet and for a picture with no bytes.
#[must_use]
pub fn picture_bullet_size_px(props: &ParagraphProperties, text_font_size_pt: f64) -> Option<f64> {
    let Some(BulletType::Picture { bytes, .. }) = props.bullet.as_ref() else {
        return None;
    };
    if bytes.is_empty() {
        return None;
    }
    Some(bullet_font_size_pt(props, text_font_size_pt) * PICTURE_BULLET_SCALE * PX_PER_PT)
}

/// How wide a bullet draws, in pixels.
///
/// Measured in the face the bullet is drawn in: its `buFont`, falling back
/// to the first run's families, and the first run's weight. `chain` is
/// the `font-family` chain the bullet is written with, for a
/// browser-backed measurer; a measurer reading faces ignores it.
#[must_use]
pub fn bullet_width_px(
    bullet_text: &str,
    props: &ParagraphProperties,
    first_run: Option<&RunProperties>,
    text_font_size_pt: f64,
    measurer: &dyn TextMeasurer,
    chain: Option<&str>,
) -> f64 {
    let family = props
        .bullet_font
        .as_deref()
        .or_else(|| first_run.and_then(|run| run.font_family.as_deref()));
    let family_ea = first_run.and_then(|run| run.font_family_ea.as_deref());
    measurer.measure_text_width_with_chain(
        bullet_text,
        bullet_font_size_pt(props, text_font_size_pt),
        FontStyle {
            bold: first_run.is_some_and(|run| run.bold.unwrap_or(false)),
            italic: false,
        },
        family,
        family_ea,
        chain,
    )
}

/// The size the first line's text of `para` is drawn at, in points.
fn first_run_size_pt(para: &Paragraph, default_font_size: f64, font_scale: f64) -> f64 {
    first_text_run(para)
        .and_then(|run| run.properties.font_size.map(Pt::raw))
        .unwrap_or(default_font_size)
        * font_scale
}

/// The width of a paragraph's bullet: its glyphs measured, or the square
/// a picture bullet draws in, or zero without a bullet.
#[must_use]
pub fn bullet_extent_px(
    para: &Paragraph,
    bullet_text: Option<&str>,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain: Option<&str>,
) -> f64 {
    let first_run = first_text_run(para).map(|run| &run.properties);
    let run_size_pt = first_run_size_pt(para, default_font_size, font_scale);
    match (
        bullet_text,
        picture_bullet_size_px(&para.properties, run_size_pt),
    ) {
        (_, Some(side)) => side,
        (Some(text), None) => bullet_width_px(
            text,
            &para.properties,
            first_run,
            run_size_pt,
            measurer,
            chain,
        ),
        (None, None) => 0.0,
    }
}

/// Whether a paragraph's lines start at the edge its bullet hangs from:
/// left-aligned or justified for a left-to-right paragraph, right-aligned
/// or justified for a right-to-left one, and either where it names no
/// alignment.
#[must_use]
pub fn start_aligned(props: &ParagraphProperties) -> bool {
    match props.alignment {
        None | Some(ParagraphAlignment::Just) => true,
        Some(ParagraphAlignment::L) => !props.rtl,
        Some(ParagraphAlignment::R) => props.rtl,
        Some(_) => false,
    }
}

/// Where the first line of a bulleted paragraph starts its text, in the
/// paragraph's own direction: coordinates grow away from the edge the
/// bullet hangs from, so a right-to-left paragraph hands in its
/// positions mirrored (negated) and reads the answer back the same way.
///
/// `text_start_x` is where the text starts when the bullet fits its
/// hanging indent and `bullet_end_x` where the bullet's drawing ends. The
/// answer is `text_start_x` when the bullet ends before it, or the
/// paragraph is not start-aligned; otherwise the bullet's end, where the
/// text follows it directly.
#[must_use]
pub fn first_line_text_x(props: &ParagraphProperties, text_start_x: f64, bullet_end_x: f64) -> f64 {
    // A hair of tolerance: a measured width that lands on the margin to
    // within rounding has not overrun it.
    if !start_aligned(props) || bullet_end_x <= text_start_x + 0.01 {
        return text_start_x;
    }
    bullet_end_x
}

/// Where a paragraph's column lies and where its bullet hangs, from the
/// body's insets and the paragraph's own margins, with a right-to-left
/// paragraph mirrored: its `marL` and `indent` come off the right inset
/// and its `marR` off the left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParagraphColumn {
    /// The column's left edge: where a left-to-right line starts.
    pub left: f64,
    /// The column's right edge: where a right-to-left line starts.
    pub right: f64,
    /// The bullet's anchor: its left edge for a left-to-right paragraph,
    /// its right edge for a right-to-left one. A negative `indent` hangs
    /// it that far out from the edge the text starts at, but never past
    /// the inset; a positive one leaves it at that edge.
    pub bullet_anchor: f64,
    /// How far in from the column's start edge the first line's text
    /// starts behind a bullet that fits, in px, in the paragraph's own
    /// direction. `PowerPoint` measures: `marL` 0 and `indent` +34 px
    /// puts the bullet at 0 and the text at 34; `marL` 24 and `indent`
    /// +34 puts them at 24 and 58; `marL` 24 and `indent` -34, whose
    /// bullet would stand 10 px outside the inset, puts them at 0 and 34.
    pub bullet_text_offset: f64,
    /// The inset the paragraph's tab stops are measured from: the body's
    /// left inset, or its right one for a right-to-left paragraph.
    pub inset_start: f64,
    /// The paragraph margin that lies on the right: `marR`, or `marL`
    /// for a right-to-left paragraph.
    pub margin_at_right: f64,
    /// `indent`, in px: how far the first line starts in from the
    /// column's start edge when no bullet is drawn, negative for the
    /// outdent of a hanging indent. With a bullet the first line starts
    /// at the edge and the bullet takes the indent instead.
    pub first_line_indent: f64,
}

impl ParagraphColumn {
    /// The column of `props` in a body `width` wide with `inset_left`
    /// and `inset_right`.
    #[must_use]
    pub fn new(props: &ParagraphProperties, width: f64, inset_left: f64, inset_right: f64) -> Self {
        let margin_left = props.margin_left.map_or(0.0, Emu::to_pixels);
        let margin_right = props.margin_right.map_or(0.0, Emu::to_pixels);
        let indent = props.indent.map_or(0.0, Emu::to_pixels);
        // In the paragraph's own direction: how far in from the start
        // inset the bullet stands, and how far past the column's edge the
        // text behind it starts.
        let bullet_in = if indent >= 0.0 {
            margin_left
        } else {
            (margin_left + indent).max(0.0)
        };
        let bullet_text_offset = if indent >= 0.0 {
            indent
        } else {
            bullet_in - indent - margin_left
        };
        if props.rtl {
            let right = width - inset_right - margin_left;
            Self {
                left: inset_left + margin_right,
                right,
                bullet_anchor: width - inset_right - bullet_in,
                bullet_text_offset,
                inset_start: width - inset_right,
                margin_at_right: margin_left,
                first_line_indent: indent,
            }
        } else {
            let left = inset_left + margin_left;
            Self {
                left,
                right: width - inset_right - margin_right,
                bullet_anchor: inset_left + bullet_in,
                bullet_text_offset,
                inset_start: inset_left,
                margin_at_right: margin_right,
                first_line_indent: indent,
            }
        }
    }

    /// How far the paragraph's first line starts in from the column's
    /// start edge, in the paragraph's own direction: the bullet's push
    /// (`shift`, from [`first_line_shift`]) when a bullet is drawn, the
    /// paragraph's `indent` when none is. `PowerPoint` applies `indent` to
    /// the first line whether or not a bullet is drawn: a hanging indent
    /// without a bullet outdents the first line to `marL + indent`, and a
    /// positive `indent` is a first-line indent.
    ///
    /// The first line's width shrinks by the amount either way.
    #[must_use]
    pub fn first_line_offset(&self, bullet_drawn: bool, shift: f64) -> f64 {
        if bullet_drawn {
            shift
        } else {
            self.first_line_indent
        }
    }

    /// How far in from the inset its tab stops count from its lines
    /// start, in px: `marL` from the inset the paragraph reads from.
    #[must_use]
    pub fn tab_origin(&self, rtl: bool) -> f64 {
        if rtl {
            self.inset_start - self.right
        } else {
            self.left - self.inset_start
        }
    }

    /// How wide the column is.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    /// The right margin the alignment helpers take: the body's right
    /// inset plus the paragraph margin that lies on the right.
    #[must_use]
    pub fn margin_right_px(&self, inset_right: f64) -> f64 {
        inset_right + self.margin_at_right
    }
}

/// Where a first line's start moves for `offset`: the whole of it for a
/// start-aligned paragraph, half for a centred one (its line is centred
/// in the narrowed column), nothing for an end-aligned one (its line
/// ends where every line ends). Signed for the paragraph's direction:
/// positive moves a left-to-right line right and a right-to-left line
/// left.
#[must_use]
pub fn first_line_start_shift(props: &ParagraphProperties, offset: f64) -> f64 {
    let along = if start_aligned(props) {
        offset
    } else if matches!(props.alignment, Some(ParagraphAlignment::Ctr)) {
        offset / 2.0
    } else {
        0.0
    };
    if props.rtl { -along } else { along }
}

/// How far a bulleted paragraph's first line starts in from `marL`, in
/// the paragraph's own direction: zero unless the bullet is wider than
/// the hanging indent, in which case it is the distance to the bullet's
/// end.
#[must_use]
pub fn first_line_shift(
    para: &Paragraph,
    bullet_text: Option<&str>,
    column: ParagraphColumn,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain: Option<&str>,
) -> f64 {
    let width = bullet_extent_px(
        para,
        bullet_text,
        default_font_size,
        font_scale,
        measurer,
        chain,
    );
    if width <= 0.0 {
        return 0.0;
    }
    // In the paragraph's own direction: a right-to-left paragraph is read
    // mirrored, every position negated, so the bullet's far end is its
    // left edge.
    let (edge, bullet_end) = if para.properties.rtl {
        (-column.right, -(column.bullet_anchor - width))
    } else {
        (column.left, column.bullet_anchor + width)
    };
    first_line_text_x(
        &para.properties,
        edge + column.bullet_text_offset,
        bullet_end,
    ) - edge
}

/// Whether `para` draws a bullet: a glyph bullet with text, or a picture.
#[must_use]
pub fn bullet_drawn(
    para: &Paragraph,
    bullet_text: Option<&str>,
    default_font_size: f64,
    font_scale: f64,
) -> bool {
    bullet_text.is_some()
        || picture_bullet_size_px(
            &para.properties,
            first_run_size_pt(para, default_font_size, font_scale),
        )
        .is_some()
}

/// What a paragraph's own margins, indent and bullet take from the
/// column its body offers, in px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParagraphRoom {
    /// `marL + marR`: what every line of the paragraph gives up.
    pub margins: f64,
    /// How much further in the first line starts, in the paragraph's own
    /// direction: the bullet's push, or `indent` when no bullet is drawn.
    /// Negative for a hanging indent's outdent, which gives the first
    /// line more room than the rest.
    pub first_line_offset: f64,
    /// How far in from the inset the lines after the first start: the
    /// origin the tab stops count from.
    pub tab_origin: f64,
}

impl ParagraphRoom {
    /// The column the paragraph wraps in, inside a body column `width`
    /// wide, breaking lines on `column`'s rules.
    #[must_use]
    pub fn wrap_column(
        &self,
        column: &crate::text_wrap::WrapColumn,
    ) -> crate::text_wrap::WrapColumn {
        let width = column.width - self.margins;
        crate::text_wrap::WrapColumn {
            width,
            first_line_width: width - self.first_line_offset,
            kinsoku: column.kinsoku.clone(),
            line_start: self.tab_origin,
            first_line_start: self.tab_origin + self.first_line_offset,
        }
    }

    /// The room a line of the paragraph takes beside its words: the
    /// margins, and for the first line its offset too.
    #[must_use]
    pub fn beside_line(&self, first_line: bool) -> f64 {
        if first_line {
            self.margins + self.first_line_offset
        } else {
            self.margins
        }
    }
}

/// Every paragraph's room, in order, numbering the auto-numbered ones as
/// the drawing numbers them.
///
/// The bullet is measured with no family chain, which is what a measurer
/// reading faces answers whatever chain it is handed.
#[must_use]
pub fn paragraph_rooms(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Vec<ParagraphRoom> {
    let mut counters = AutoNumCounters::new();
    paragraphs
        .iter()
        .map(|para| {
            let column = ParagraphColumn::new(&para.properties, 0.0, 0.0, 0.0);
            let bullet_text = counters.next_bullet(&para.properties, paragraph_has_text(para));
            let shift = first_line_shift(
                para,
                bullet_text.as_deref(),
                column,
                default_font_size,
                font_scale,
                measurer,
                None,
            );
            let drawn = bullet_drawn(para, bullet_text.as_deref(), default_font_size, font_scale);
            let margins = para.properties.margin_left.map_or(0.0, Emu::to_pixels)
                + para.properties.margin_right.map_or(0.0, Emu::to_pixels);
            ParagraphRoom {
                margins,
                first_line_offset: column.first_line_offset(drawn, shift),
                tab_origin: column.tab_origin(para.properties.rtl),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HeuristicTextMeasurer;
    use crate::text_model::RunProperties;

    fn px(pixels: f64) -> Emu {
        Emu::from_f64(pixels * 9525.0)
    }

    fn paragraph(props: ParagraphProperties, text: &str) -> Paragraph {
        Paragraph {
            runs: vec![TextRun {
                text: text.to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt(20.0)),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties: props,
            end_para_run_properties: None,
        }
    }

    #[test]
    fn auto_numbers_format_as_their_scheme_writes_them() {
        assert_eq!(format_auto_num(AutoNumScheme::ArabicPeriod, 7), "7.");
        assert_eq!(format_auto_num(AutoNumScheme::ArabicParenBoth, 3), "(3)");
        assert_eq!(format_auto_num(AutoNumScheme::AlphaLcParenBoth, 2), "(b)");
        assert_eq!(format_auto_num(AutoNumScheme::RomanUcParenR, 4), "IV)");
        assert_eq!(format_auto_num(AutoNumScheme::RomanLcParenBoth, 9), "(ix)");
        assert_eq!(
            format_auto_num(AutoNumScheme::RomanUcPeriod, 1944),
            "MCMXLIV."
        );
        assert_eq!(format_auto_num(AutoNumScheme::AlphaUcPeriod, 27), "AA.");
        assert_eq!(format_auto_num(AutoNumScheme::AlphaUcPeriod, 53), "BA.");
        assert_eq!(format_auto_num(AutoNumScheme::RomanUcPeriod, 0), ".");
    }

    #[test]
    fn margins_narrow_every_line_and_indent_the_first() {
        let props = ParagraphProperties {
            margin_left: Some(px(30.0)),
            margin_right: Some(px(10.0)),
            indent: Some(px(12.0)),
            ..ParagraphProperties::default()
        };
        let rooms = paragraph_rooms(
            &[paragraph(props, "words")],
            18.0,
            1.0,
            &HeuristicTextMeasurer,
        );
        assert!((rooms[0].margins - 40.0).abs() < 0.01, "{rooms:?}");
        assert!((rooms[0].first_line_offset - 12.0).abs() < 0.01);
        assert!((rooms[0].tab_origin - 30.0).abs() < 0.01);
        let column = rooms[0].wrap_column(&crate::text_wrap::WrapColumn::new(200.0));
        assert!((column.width - 160.0).abs() < 0.01);
        assert!((column.first_line_width - 148.0).abs() < 0.01);
    }

    #[test]
    fn a_bullet_that_fits_its_hanging_indent_leaves_the_first_line_at_the_margin() {
        let props = ParagraphProperties {
            margin_left: Some(px(40.0)),
            indent: Some(px(-40.0)),
            bullet: Some(BulletType::Char {
                char: "\u{2022}".to_owned(),
            }),
            ..ParagraphProperties::default()
        };
        let rooms = paragraph_rooms(
            &[paragraph(props, "words")],
            18.0,
            1.0,
            &HeuristicTextMeasurer,
        );
        assert!(rooms[0].first_line_offset.abs() < 0.01, "{rooms:?}");
    }

    #[test]
    fn a_bullet_wider_than_its_hanging_indent_pushes_the_first_line() {
        let props = ParagraphProperties {
            margin_left: Some(px(4.0)),
            indent: Some(px(-4.0)),
            bullet: Some(BulletType::AutoNum {
                scheme: AutoNumScheme::ArabicPeriod,
                start_at: 10,
            }),
            ..ParagraphProperties::default()
        };
        let rooms = paragraph_rooms(
            &[paragraph(props, "words")],
            18.0,
            1.0,
            &HeuristicTextMeasurer,
        );
        assert!(rooms[0].first_line_offset > 4.0, "{rooms:?}");
    }
}
