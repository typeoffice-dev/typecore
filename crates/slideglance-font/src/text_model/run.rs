//! Text runs, run properties and the tokens they are written in.

use super::*;

/// One text run (`<a:r>` or `<a:fld>` or `<a:br>`). A line break inside a
/// paragraph is a run whose text is `"\n"`: that is what the parser makes
/// of `<a:br>`, what a built deck holds, and what the renderer and the
/// wrapper break on. There is no other form.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    /// Run text content.
    pub text: String,
    /// Run properties (`<a:rPr>`).
    pub properties: RunProperties,
    /// `<a:fld @type>` value when this run originates from a field. The
    /// renderer substitutes the run's text based on this hint (e.g. current
    /// slide number for `"slidenum"`, current date for `"datetime*"`).
    /// Plain runs leave this `None`.
    pub field_type: Option<String>,
}

/// `<a:hlinkClick>` · `<a:hlinkHover>` · `<a:hlinkMouseOver>` payload. A
/// hover link sits in its own field on the run, shape or picture that
/// carries it (`mouse_over_hyperlink`), so one element can hold both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hyperlink {
    /// The relationship's target: a URL for an external link, and empty
    /// for an action that names none.
    ///
    /// A slide jump carries the target part's name alone (`slide3.xml`),
    /// not the path the declaring part spells it by. A relationship
    /// target is relative to the part declaring it, so the same jump is
    /// written `slide3.xml` on a slide and `../slides/slide3.xml` on a
    /// chart's user shapes part; keeping the name alone means a link
    /// carries the same value wherever it sits, and it is what
    /// [`HyperlinkAction::Slide`]'s own number is read from.
    pub url: String,
    /// `@tooltip`.
    pub tooltip: Option<String>,
    /// `@action`, when the link runs a PowerPoint action rather than
    /// opening `url`.
    pub action: Option<HyperlinkAction>,
}

/// `<a:hlinkClick @action>`: the `ppaction://` actions.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum HyperlinkAction {
    /// `ppaction://hlinksldjump`: go to the slide with this 1-based number.
    /// `parse_slide` alone takes the number from the target part's file
    /// name; a deck parse sets it from the slide order.
    Slide(u32),
    /// `ppaction://hlinkshowjump?jump=nextslide`.
    NextSlide,
    /// `ppaction://hlinkshowjump?jump=previousslide`.
    PreviousSlide,
    /// `ppaction://hlinkshowjump?jump=firstslide`.
    FirstSlide,
    /// `ppaction://hlinkshowjump?jump=lastslide`.
    LastSlide,
    /// `ppaction://hlinkshowjump?jump=endshow`.
    EndShow,
    /// `ppaction://hlinkshowjump?jump=lastslideviewed`.
    LastSlideViewed,
    /// `ppaction://customshow?id=..&return=..`: play custom show `id`, and with `back` return
    /// to the slide that held the link after it.
    CustomShow {
        /// The custom show's `p:custShow@id`.
        id: u32,
        /// Whether the show returns to the slide that held the link (`return=true`).
        back: bool,
    },
    /// `ppaction://hlinkfile`: open the file at `url`.
    File,
    /// `ppaction://hlinkpres`: open the presentation at `url`.
    Presentation,
    /// `ppaction://program`: run the program at `url`.
    Program,
    /// `ppaction://ole`: an OLE verb on the target object.
    Ole,
    /// `ppaction://macro`: run the named macro.
    Macro,
    /// Any other action, kept as written.
    Custom(String),
}

/// `<a:ln>` outline applied to text glyphs.
#[derive(Clone, Debug, PartialEq)]
pub struct TextOutline {
    /// Stroke width.
    pub width: Emu,
}

/// `<a:rPr>`: full run properties (final, post-inheritance).
//
// OOXML `<a:rPr>` exposes strikethrough and its neighbours as independent
// boolean attributes, and a run's `<a:br>` is one more. Collapsing them
// into a bitflag would lose direct field access at every call site for no
// real benefit: the renderer inspects them individually anyway.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Default)]
pub struct RunProperties {
    /// Font size (`<a:rPr @sz>`, which OOXML stores as 100ths of a point; the
    /// parser converts to [`Pt`] on the way in).
    pub font_size: Option<Pt>,
    /// `<a:latin @typeface>`.
    pub font_family: Option<String>,
    /// `<a:ea @typeface>`.
    pub font_family_ea: Option<String>,
    /// `<a:cs @typeface>`.
    pub font_family_cs: Option<String>,
    /// `<a:rPr @b>`: `Some(true)` for bold, `Some(false)` for a run that
    /// says it is not bold, and `None` for one that says nothing.
    ///
    /// The three are not the same. A table style's `<a:tcTxStyle b="on">`
    /// applies to a run that said nothing and must leave a run that said
    /// `b="0"` alone, and only a tri-state can tell those apart. A reader
    /// that wants the drawn weight asks for `bold.unwrap_or(false)`, which
    /// is the schema's own default.
    pub bold: Option<bool>,
    /// `<a:rPr @i>`, with the same three states as [`Self::bold`].
    pub italic: Option<bool>,
    /// `<a:rPr @u>`: which underline is drawn.
    ///
    /// Three states, because `u="none"` is a refusal to inherit and not
    /// a default. `None` is a run that says nothing and takes whatever
    /// the level above gives it, including the underline `PowerPoint`
    /// draws on a hyperlink. `Some(UnderlineType::None)` is a run that
    /// states it has none, which stops that inheritance. Writing
    /// nothing for the second re-reads as the first, and the words come
    /// back underlined.
    pub underline: Option<UnderlineType>,
    /// `<a:uLn>`: the underline's own stroke. `None` is `<a:uLnTx/>` or
    /// nothing at all, which both mean the underline takes the text's.
    ///
    /// A [`TextOutline`] rather than a shape outline, because that is what
    /// the run already models its own `<a:ln>` as.
    pub underline_line: Option<TextOutline>,
    /// `<a:rPr @kumimoji>`: whether digits and Latin letters stand upright
    /// inside vertical East Asian text instead of lying on their side.
    ///
    /// The attribute is one flag for every East Asian script, so Hangul,
    /// Japanese, Simplified and Traditional Chinese are read, drawn and
    /// written through this one field; none of them has a path of its own.
    pub kumimoji: Option<bool>,
    /// `<a:rPr @normalizeH>`: whether every character is drawn at the same
    /// height, which is what a run of mixed scripts uses to line up.
    pub normalize_heights: Option<bool>,
    /// `<a:rPr><a:rtl val="...">`: the run's own text runs right to left.
    ///
    /// The paragraph carries its own direction on
    /// [`ParagraphProperties::rtl`]; this one is the run's, which a
    /// paragraph of mixed directions needs.
    pub right_to_left: Option<bool>,
    /// `<a:rPr @strike>`: which strikethrough is drawn, one line or two.
    ///
    /// Three states, for the reason [`Self::underline`] records:
    /// `strike="noStrike"` stops a level above from striking the run
    /// through, and writing nothing for it re-reads as a run that said
    /// nothing and takes the line back.
    pub strike: Option<StrikeType>,
    /// `<a:rPr @baseline>`: the superscript or subscript shift as a
    /// percentage of a line, positive upward. The attribute carries
    /// thousandths, so `30000` there is `30.0` here; `0.0` is a run on
    /// the baseline.
    pub baseline: f64,
    /// `<a:hlinkClick>`.
    pub hyperlink: Option<Hyperlink>,
    /// `<a:ln>` text outline.
    pub outline: Option<TextOutline>,
    /// `<a:sym @typeface>`: symbol font for private-use area codepoints.
    pub font_family_sym: Option<String>,
    /// `<a:rPr @kern>`: kern-pair activation threshold (half-points).
    /// When `Some(threshold)`, TTF kern table pairs are applied when the
    /// rendered font size exceeds `threshold`.
    pub kern: Option<HundredthPt>,
    /// `<a:rPr @cap>`: the casing the run's letters are drawn in.
    ///
    /// Three states, for the reason [`Self::underline`] records.
    /// `cap="none"` is a refusal to inherit rather than a default: a run
    /// that states it stops a level above from drawing its letters as
    /// small or full capitals, and writing nothing for it re-reads as a
    /// run that said nothing and takes that casing back.
    pub caps: Option<TextCaps>,
    /// `<a:rPr @spc>`: character spacing (hundredths of a point).
    /// Positive = expanded, negative = condensed.
    pub char_spacing: Option<HundredthPt>,
    /// `<a:rPr @lang>`: the run's language tag, such as `en-US`.
    pub lang: Option<String>,
    /// `<a:rPr @altLang>`: the language of the run's East Asian text.
    pub alt_lang: Option<String>,
    /// `<a:hlinkMouseOver>`: where hovering the run goes.
    pub mouse_over_hyperlink: Option<Hyperlink>,
    /// The OMML markup of the `a14:m` this run stands in for, when the
    /// run came from an `mc:AlternateContent` holding math; the run's
    /// `text` is then the `mc:Fallback` text. `None` for an ordinary run.
    pub math: Option<String>,
    /// The `<m:mathPr>` of [`Self::math`], read out of it. Where this is
    /// `Some`, a writer states it in place of whatever `<m:mathPr>` the
    /// markup carries, so an edit made here reaches the file, and an
    /// empty one writes the equation with none. `None` leaves the markup's
    /// own `<m:mathPr>`, if it has one, as it stands: OMML generated
    /// elsewhere carries its settings in the markup alone.
    /// The width, in points, the equation of [`Self::math`] breaks into
    /// lines at. A render sets this on its own copy of a body, from the
    /// column the paragraph is laid out in, so it is neither read from a
    /// file nor written to one: an equation's text cannot state it.
    pub math_wrap_width: Option<Pt>,
}

token_enum! {
    /// `<a:pPr @fontAlgn>`: `ST_TextFontAlignType`, which line of the font
    /// the characters of a line sit on.
    FontAlignment("ST_TextFontAlignType") {
        Auto => "auto",
        Top => "t",
        Center => "ctr",
        Baseline => "base",
        Bottom => "b",
    }
}

impl Default for FontAlignment {
    /// `auto`, the schema default.
    fn default() -> Self {
        Self::Auto
    }
}

token_enum! {
    /// `<a:bodyPr @horzOverflow>`: `ST_TextHorzOverflowType`.
    HorizontalOverflow("ST_TextHorzOverflowType") {
        Overflow => "overflow",
        Clip => "clip",
    }
}

impl Default for HorizontalOverflow {
    /// `overflow`, the schema default.
    fn default() -> Self {
        Self::Overflow
    }
}

token_enum! {
    /// `<a:bodyPr @vertOverflow>`: `ST_TextVertOverflowType`.
    VerticalOverflow("ST_TextVertOverflowType") {
        Overflow => "overflow",
        Ellipsis => "ellipsis",
        Clip => "clip",
    }
}

impl Default for VerticalOverflow {
    /// `overflow`, the schema default.
    fn default() -> Self {
        Self::Overflow
    }
}

token_enum! {
    /// `<a:rPr @cap>`: `ST_TextCapsType`, how the run's letters are cased
    /// when they are drawn. The stored text keeps its own case either way,
    /// so this states a drawing rule and never a change to the characters.
    TextCaps("ST_TextCapsType") {
        None => "none",
        Small => "small",
        All => "all",
    }
}

token_enum! {
    /// `<a:rPr @u>`: `ST_TextUnderlineType`, `none` and the 17 drawn kinds.
    UnderlineType("ST_TextUnderlineType") {
        None => "none",
        Words => "words",
        Single => "sng",
        Double => "dbl",
        Heavy => "heavy",
        Dotted => "dotted",
        DottedHeavy => "dottedHeavy",
        Dash => "dash",
        DashHeavy => "dashHeavy",
        DashLong => "dashLong",
        DashLongHeavy => "dashLongHeavy",
        DotDash => "dotDash",
        DotDashHeavy => "dotDashHeavy",
        DotDotDash => "dotDotDash",
        DotDotDashHeavy => "dotDotDashHeavy",
        Wavy => "wavy",
        WavyHeavy => "wavyHeavy",
        WavyDouble => "wavyDbl",
    }
}

impl Default for UnderlineType {
    /// `none`: a run without `@u` has no underline.
    fn default() -> Self {
        Self::None
    }
}

impl UnderlineType {
    /// Whether an underline is drawn at all: true for every kind but
    /// [`UnderlineType::None`].
    #[must_use]
    pub const fn is_drawn(self) -> bool {
        !matches!(self, Self::None)
    }
}

token_enum! {
    /// `<a:rPr @strike>`: `ST_TextStrikeType`, no line, one line or two
    /// through the text.
    StrikeType("ST_TextStrikeType") {
        None => "noStrike",
        Single => "sngStrike",
        Double => "dblStrike",
    }
}

impl Default for StrikeType {
    /// `noStrike`: a run without `@strike` is not struck through.
    fn default() -> Self {
        Self::None
    }
}

impl StrikeType {
    /// Whether a line is drawn at all: true for every kind but
    /// [`StrikeType::None`].
    #[must_use]
    pub const fn is_drawn(self) -> bool {
        !matches!(self, Self::None)
    }
}
