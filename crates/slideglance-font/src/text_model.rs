//! The text the font crate measures and shapes: bodies, paragraphs and runs with the
//! values that apply to them, every inherited value already resolved. These are the
//! measuring subset of the model's text, so the font crate depends on no model type;
//! `slideglance-text` fills them from the model's applied values.

use std::collections::BTreeMap;

use slideglance_units::{Emu, HundredthPt, Pt};

use token::token_enum;

pub(crate) mod token;

/// `<p:txBody>`: paragraphs plus body-level box properties.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBody {
    /// Paragraphs in source order.
    pub paragraphs: Vec<Paragraph>,
    /// `<a:bodyPr>` body properties.
    pub body_properties: BodyProperties,
}

/// `<a:prstTxWarp>`: a `WordArt` warp preset and the adjust values the
/// deck states for it.
///
/// The adjust values are named by the preset's own `<a:avLst>` (`adj`,
/// `adj1`, `adj2`) and mean nothing apart from it, which is why the two
/// travel as one value: the same `adj` is an angle for `textArchUp` and a
/// fraction of the height for `textInflate`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextWarp {
    /// `@prst`: the `ST_TextShapeType` preset name, never `textNoShape`.
    pub preset: String,
    /// `<a:avLst>`: adjust value name to its `val` operand. A preset
    /// adjust value the deck leaves out takes the preset's default.
    pub adjust_values: BTreeMap<String, f64>,
}

impl TextWarp {
    /// A warp at the preset's default adjust values.
    #[must_use]
    pub fn preset(name: &str) -> Self {
        Self {
            preset: name.to_owned(),
            adjust_values: BTreeMap::new(),
        }
    }
}

/// `<a:bodyPr>` text-frame properties.
// `<a:bodyPr>` states wrapping, anchoring and overflow as independent
// boolean attributes; a bitflag would hide which one a call site reads.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq)]
pub struct BodyProperties {
    /// Vertical anchor (`@anchor`).
    pub anchor: VerticalAnchor,
    /// Left inset.
    pub margin_left: Emu,
    /// Right inset.
    pub margin_right: Emu,
    /// Top inset.
    pub margin_top: Emu,
    /// Bottom inset.
    pub margin_bottom: Emu,
    /// Word wrap mode (`@wrap`).
    pub wrap: WrapMode,
    /// Auto-fit mode.
    pub auto_fit: AutoFit,
    /// `<a:normAutofit @fontScale>`: 1.0 if unset.
    pub font_scale: f64,
    /// `<a:normAutofit @lnSpcReduction>`: line-spacing reduction in 0-1.
    pub ln_spc_reduction: f64,
    /// `<a:bodyPr @numCol>`.
    pub num_col: u32,
    /// `<a:bodyPr @spcCol>`: the gap between two of those columns.
    pub column_spacing: Emu,
    /// `<a:bodyPr @rtlCol>`: the columns run right to left, so the first
    /// one is the rightmost.
    pub rtl_columns: bool,
    /// `<a:bodyPr @upright>`: the text stays upright while the shape it
    /// sits in is turned.
    pub upright: bool,
    /// `<a:bodyPr @rot>`: the text turned inside its shape, in degrees
    /// clockwise (OOXML stores 1/60000 degree); 0 is the schema default.
    pub rotation: f64,
    /// `<a:bodyPr @horzOverflow>`: what becomes of text wider than the
    /// shape.
    pub horizontal_overflow: HorizontalOverflow,
    /// `<a:bodyPr @vertOverflow>`: what becomes of text taller than it.
    pub vertical_overflow: VerticalOverflow,
    /// Vertical text mode.
    pub vert: TextVerticalType,
    /// `<a:bodyPr @spcFirstLastPara>`: when **false** (the spec default,
    /// ECMA-376 Part 1 §21.1.2.1.5), the renderer must IGNORE the
    /// `<a:spcBef>` of the first paragraph and the `<a:spcAft>` of the
    /// last paragraph in this text body. `PowerPoint` sets this to true
    /// to honor those margins; without that flag the text body's outer
    /// edges hug the frame regardless of paragraph spacing values
    /// inherited from master / layout list-styles.
    pub spc_first_last_para: bool,
    /// `<a:bodyPr @compatLnSpc>`: when **true**, line spacing is
    /// computed in a simplistic manner: `line_height = font_size ×
    /// lineSpacing_factor`, ignoring the font's natural ascent /
    /// descent / linegap. When **false** (the default per ECMA-376
    /// §21.1.2.1.4), the natural line height drives the spacing
    /// factor. `PowerPoint`'s compat-mode flag exists so legacy decks
    /// that hard-coded text-frame heights based on font size keep
    /// rendering at their original layout; modern decks leave it
    /// false and use natural metrics.
    pub compat_ln_spc: bool,
    /// `WordArt` warp (`<a:bodyPr><a:prstTxWarp prst="textArchUp"/>`).
    pub prst_tx_warp: Option<TextWarp>,
    /// `<a:bodyPr @anchorCtr>`: the text is centred across the frame as
    /// well as anchored; false is the schema default.
    pub anchor_center: bool,
    /// `<a:bodyPr><a:flatTx @z>`: the depth the text sits at in the
    /// body's 3D scene, with no extrusion of its own.
    ///
    /// `EG_Text3D` is a choice, so a body states this or an `<a:sp3d>`
    /// and never both. `None` means it states neither.
    pub flat_text_z: Option<Emu>,
    /// The height the layout that placed this `spAutoFit` frame measured
    /// its words at, in px and without the insets: a renderer grows the
    /// frame by it as it would by a height it measured, and measures
    /// nothing for it.
    ///
    /// No file states it. A parsed `spAutoFit` frame carries `None` and is
    /// measured when it is drawn; a frame the layout placed by its words
    /// was measured there, and measuring them again answers the same
    /// height at the cost of every run on every frame drawn.
    ///
    /// It never crosses the wire: a model read back from JSON has it
    /// `None`, which costs a measurement and changes no drawing.
    pub laid_out_text_height: Option<f64>,
}

impl Default for BodyProperties {
    /// The values `<a:bodyPr>` carries when it states none of its own:
    /// ECMA-376's insets of 91440 and 45720 EMU, square wrapping, no
    /// auto-fit, one column and horizontal text.
    fn default() -> Self {
        Self {
            anchor: VerticalAnchor::T,
            margin_left: Emu::new(91_440),
            margin_right: Emu::new(91_440),
            margin_top: Emu::new(45_720),
            margin_bottom: Emu::new(45_720),
            wrap: WrapMode::Square,
            auto_fit: AutoFit::NoAutofit,
            font_scale: 1.0,
            ln_spc_reduction: 0.0,
            num_col: 1,
            column_spacing: Emu::new(0),
            rtl_columns: false,
            upright: false,
            rotation: 0.0,
            horizontal_overflow: HorizontalOverflow::Overflow,
            vertical_overflow: VerticalOverflow::Overflow,
            vert: TextVerticalType::Horz,
            spc_first_last_para: false,
            compat_ln_spc: false,
            prst_tx_warp: None,
            anchor_center: false,
            flat_text_z: None,
            laid_out_text_height: None,
        }
    }
}

/// `<a:bodyPr @anchor>`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum VerticalAnchor {
    /// Top.
    #[default]
    T,
    /// Center.
    Ctr,
    /// Bottom.
    B,
}

/// `<a:bodyPr @wrap>`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum WrapMode {
    /// Word-wrap inside the box bounds.
    #[default]
    Square,
    /// No wrapping.
    None,
}

/// `<a:bodyPr>` auto-fit family.
//
// All three variants end in "Autofit" because the OOXML schema names the
// elements `noAutofit` / `normAutofit` / `spAutoFit` directly. Renaming to
// drop the suffix would lose that bidirectional mapping with the source XML.
#[allow(clippy::enum_variant_names)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum AutoFit {
    /// `<a:noAutofit/>`.
    #[default]
    NoAutofit,
    /// `<a:normAutofit/>`.
    NormAutofit,
    /// `<a:spAutoFit/>`.
    SpAutofit,
}

/// `<a:bodyPr @vert>`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextVerticalType {
    /// Horizontal text.
    #[default]
    Horz,
    /// 90-degree rotated.
    Vert,
    /// 270-degree rotated.
    Vert270,
    /// East-Asian vertical.
    EaVert,
    /// `WordArt` vertical.
    WordArtVert,
    /// Mongolian vertical.
    MongolianVert,
}

/// One paragraph (`<a:p>`).
#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    /// Runs (`<a:r>`/`<a:fld>`/`<a:br>`) in source order.
    pub runs: Vec<TextRun>,
    /// Paragraph properties (`<a:pPr>`).
    pub properties: ParagraphProperties,
    /// `<a:endParaRPr>`: applies to a virtual end-of-paragraph run when no
    /// explicit run carries the formatting (used for caret position and
    /// trailing newlines).
    pub end_para_run_properties: Option<RunProperties>,
}

/// `<a:pPr @algn>` (paragraph alignment).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ParagraphAlignment {
    /// Left.
    L,
    /// Center.
    Ctr,
    /// Right.
    R,
    /// Justify.
    Just,
}

/// `<a:pPr @algn>` for [`DefaultParagraphLevelProperties`]: the same set as
/// [`ParagraphAlignment`], kept as a distinct alias so the two attributes'
/// types don't merge silently if one of them grows a variant the other
/// doesn't have.
pub use ParagraphAlignment as DefaultParagraphAlignment;

/// `<a:buAutoNum @type>`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum AutoNumScheme {
    /// `1.`, `2.`, ...
    ArabicPeriod,
    /// `1)`, `2)`, ...
    ArabicParenR,
    /// `I.`, `II.`, ... (uppercase Roman).
    RomanUcPeriod,
    /// `i.`, `ii.`, ... (lowercase Roman).
    RomanLcPeriod,
    /// `A.`, `B.`, ... (uppercase Latin).
    AlphaUcPeriod,
    /// `a.`, `b.`, ... (lowercase Latin).
    AlphaLcPeriod,
    /// `a)`, `b)`, ...
    AlphaLcParenR,
    /// `A)`, `B)`, ...
    AlphaUcParenR,
    /// `1`, `2`, ... (no period).
    ArabicPlain,
    /// `(1)`, `(2)`, ...
    ArabicParenBoth,
    /// `(a)`, `(b)`, ...
    AlphaLcParenBoth,
    /// `(A)`, `(B)`, ...
    AlphaUcParenBoth,
    /// `i)`, `ii)`, ...
    RomanLcParenR,
    /// `I)`, `II)`, ...
    RomanUcParenR,
    /// `(i)`, `(ii)`, ...
    RomanLcParenBoth,
    /// `(I)`, `(II)`, ...
    RomanUcParenBoth,
    /// `①`, `②`, ... (double-byte plain circle, CJK).
    CircleNumDbPlain,
    /// `❶`, `❷`, ... (white-on-black circle).
    CircleNumWdBlackPlain,
    /// `①`, `②`, ... (white-on-white plain circle, ASCII style).
    CircleNumWdWhitePlain,
}

/// `<a:buNone/>` / `<a:buChar/>` / `<a:buAutoNum/>` discriminator.
#[derive(Clone, Debug, PartialEq)]
pub enum BulletType {
    /// `<a:buNone/>`.
    None,
    /// `<a:buChar @char>`.
    Char {
        /// The bullet character (typically a single Unicode code point).
        char: String,
    },
    /// `<a:buAutoNum @type @startAt>`.
    AutoNum {
        /// Numbering scheme.
        scheme: AutoNumScheme,
        /// Starting number (default 1).
        start_at: u32,
    },
    /// `<a:buBlip>`: a picture bullet.
    Picture {
        /// The picture's bytes, from the part its `<a:blip r:embed>`
        /// points at.
        bytes: Vec<u8>,
        /// The picture's MIME type.
        mime: String,
    },
}

/// `<a:spcBef|spcAft>`: paragraph spacing in points or percent.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum SpacingValue {
    /// `<a:spcPts @val>`: value is in 1/100 of a point.
    Pts {
        /// The 1/100-pt amount.
        value: HundredthPt,
    },
    /// `<a:spcPct @val>`: `50000` = 50%.
    Pct {
        /// The per-mille percentage value.
        value: f64,
    },
}

/// `<a:tab>` tab stop.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TabStop {
    /// Tab stop X position (EMU).
    pub position: Emu,
    /// Tab alignment (`@algn`).
    pub alignment: TabStopAlignment,
}

/// `<a:tab @algn>`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum TabStopAlignment {
    /// Left-aligned tab.
    #[default]
    L,
    /// Centered tab.
    Ctr,
    /// Right-aligned tab.
    R,
    /// Decimal-aligned tab.
    Dec,
}

/// `<a:buClrTx>` · `<a:buFontTx>` · `<a:buSzTx>`: the bullet takes the
/// text run's own colour, font or size.
///
/// Each of the three carries no value of its own. What it carries is the
/// refusal to inherit one: a level that spells it keeps its bullet on the
/// run's property even when a level above it in the list-style chain
/// names a colour, a font or a size. Without it the resolver would walk
/// past the level and adopt the ancestor's value, which is what
/// `PowerPoint` does not do.
///
/// A set flag and a value never stand together: the parser reads the
/// reset and the value from the same level, and the reset clears the
/// value it competes with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BulletFollowsText {
    /// `<a:buClrTx>`: the bullet takes the run's colour.
    pub color: bool,
    /// `<a:buFontTx>`: the bullet takes the run's typeface.
    pub font: bool,
    /// `<a:buSzTx>`: the bullet takes the run's size.
    pub size: bool,
}

impl BulletFollowsText {
    /// Nothing is reset at this level.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            color: false,
            font: false,
            size: false,
        }
    }

    /// Whether this level resets anything at all.
    #[must_use]
    pub const fn any(self) -> bool {
        self.color || self.font || self.size
    }
}

/// `<a:pPr>`: paragraph-level properties carried alongside the run list.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ParagraphProperties {
    /// Alignment; `None` means inherited.
    pub alignment: Option<ParagraphAlignment>,
    /// `<a:lnSpc><a:spcPct @val>` as written, in thousandths of a percent:
    /// `100000` is single spacing, `200000` double.
    pub line_spacing: Option<f64>,
    /// `<a:lnSpc><a:spcPts @val>`: a fixed line height in hundredths of a
    /// point. A paragraph has one or the other.
    pub line_spacing_points: Option<HundredthPt>,
    /// `<a:spcBef>`. `None` means "inherited" (renderer treats as 0 when
    /// no inherited value resolves); `Some` is an explicit override
    /// (including a deliberate zero) that wins over the lstStyle chain.
    pub space_before: Option<SpacingValue>,
    /// `<a:spcAft>`. Same `None`-means-inherited semantics as `space_before`.
    pub space_after: Option<SpacingValue>,
    /// `<a:pPr @lvl>` (0-8).
    pub level: u8,
    /// Bullet block (`<a:buNone>` / `<a:buChar>` / `<a:buAutoNum>`).
    pub bullet: Option<BulletType>,
    /// `<a:buFont @typeface>`.
    pub bullet_font: Option<String>,
    /// `<a:buSzPct @val>`: percent of run text size.
    pub bullet_size_pct: Option<f64>,
    /// `<a:buSzPts @val>`: the bullet's size in points, stated outright
    /// rather than as a share of the text's. A paragraph states one or the
    /// other, and this one wins where both arrive.
    pub bullet_size_points: Option<Pt>,
    /// `<a:pPr @fontAlgn>`: which line of the font the characters sit on.
    pub font_alignment: Option<FontAlignment>,
    /// `<a:buClrTx>` · `<a:buFontTx>` · `<a:buSzTx>`: which bullet
    /// properties this paragraph refuses to inherit.
    pub bullet_follows_text: BulletFollowsText,
    /// `<a:pPr @marL>`: left margin (EMU).
    pub margin_left: Option<Emu>,
    /// `<a:pPr @marR>`: right margin (EMU). It narrows the column from
    /// the right as `margin_left` narrows it from the left.
    pub margin_right: Option<Emu>,
    /// `<a:pPr @indent>`: first-line indent (EMU; can be negative).
    pub indent: Option<Emu>,
    /// `<a:tabLst>` tab stops.
    pub tab_stops: Vec<TabStop>,
    /// `<a:pPr @defTabSz>`: the spacing of the default tab stops (EMU).
    /// `None` means inherited, and `PowerPoint`'s own default of one inch
    /// (914 400 EMU) where nothing in the chain names one.
    pub default_tab_size: Option<Emu>,
    /// `<a:pPr @rtl>`: the paragraph reads right to left; false is the
    /// schema default.
    pub rtl: bool,
    /// `<a:pPr @hangingPunct>`: whether closing punctuation that does
    /// not fit at the end of a line may hang past the column instead of
    /// taking the character before it down. `None` means inherited, and
    /// hanging where nothing in the chain names it: `PowerPoint` hangs a
    /// `，` or a `」` past the right inset of a body placeholder whose
    /// list styles state no `hangingPunct` at all.
    pub hanging_punctuation: Option<bool>,
    /// `<a:pPr @latinLnBrk>`: whether a line may break inside a word,
    /// Latin or Hangul, at any character. `None` means inherited, and
    /// keeping words whole where nothing names it. The parser resolves a
    /// text box of a presentation with no `<p:defaultTextStyle>` to
    /// `Some(true)`: `PowerPoint` breaks `brow|n` and `반|포한` there, and
    /// keeps both whole once the presentation carries the style.
    pub latin_line_break: Option<bool>,
    /// `<a:pPr @eaLnBrk>`: whether a line may break between two East Asian
    /// characters (Chinese, Japanese and Korean alike) rather than only at
    /// the breaks the script's words allow. `None` means inherited, and
    /// breaking where nothing in the chain names it.
    pub east_asian_line_break: Option<bool>,
    /// `<a:pPr><a:defRPr>`: the character properties a run of this
    /// paragraph takes where it states none of its own.
    ///
    /// It is where `PowerPoint` reads the text size of a chart's title,
    /// legend and axis labels, so a paragraph that carried none left
    /// those sizes with nowhere to go.
    pub default_run_properties: Option<DefaultRunProperties>,
}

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

/// `<a:defRPr>`: defaults applied when run properties are missing.
///
/// Distinct from [`RunProperties`] because every field here is optional with
/// no implicit default value (run defaults inherit upward).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DefaultRunProperties {
    /// Default font size.
    pub font_size: Option<Pt>,
    /// Default Latin font.
    pub font_family: Option<String>,
    /// Default East-Asian font.
    pub font_family_ea: Option<String>,
    /// Default complex-script font.
    pub font_family_cs: Option<String>,
    /// Bold default.
    pub bold: Option<bool>,
    /// Italic default.
    pub italic: Option<bool>,
    /// `<a:defRPr @u>`: the underline a run that states none takes.
    pub underline: Option<UnderlineType>,
    /// `<a:defRPr @strike>`: the strikethrough a run that states none
    /// takes.
    pub strike: Option<StrikeType>,
    /// `<a:defRPr @cap>`: the casing a run that states none takes.
    pub caps: Option<TextCaps>,
    /// `<a:defRPr @spc>`: the character spacing a run that states none
    /// takes, in hundredths of a point.
    pub char_spacing: Option<HundredthPt>,
    /// `<a:defRPr @kern>`: the size at and above which runs are kerned,
    /// in hundredths of a point.
    pub kern: Option<HundredthPt>,
}

/// `<a:lvlNpPr>`: defaults at one of the 9 indent levels.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DefaultParagraphLevelProperties {
    /// Default alignment.
    pub alignment: Option<ParagraphAlignment>,
    /// Default left margin.
    pub margin_left: Option<Emu>,
    /// Default right margin.
    pub margin_right: Option<Emu>,
    /// Default first-line indent.
    pub indent: Option<Emu>,
    /// Default `@defTabSz`: the spacing of the default tab stops.
    pub default_tab_size: Option<Emu>,
    /// Default bullet block.
    pub bullet: Option<BulletType>,
    /// Default bullet font.
    pub bullet_font: Option<String>,
    /// Default bullet size percentage.
    pub bullet_size_pct: Option<f64>,
    /// Default `<a:buSzPts @val>`: the bullet's size in points.
    pub bullet_size_points: Option<Pt>,
    /// `<a:buClrTx>` · `<a:buFontTx>` · `<a:buSzTx>`: which bullet
    /// properties this level refuses to inherit from the level above it.
    pub bullet_follows_text: BulletFollowsText,
    /// Default `<a:lnSpc>` value (percent × 1000, matching `Paragraph.line_spacing`).
    pub line_spacing: Option<f64>,
    /// Default `<a:lnSpc><a:spcPts>`, a fixed line height in hundredths of
    /// a point.
    pub line_spacing_points: Option<HundredthPt>,
    /// Default `<a:spcBef>` value (Pt or Pct, matching `Paragraph.space_before`).
    pub space_before: Option<SpacingValue>,
    /// Default `<a:spcAft>` value.
    pub space_after: Option<SpacingValue>,
    /// Default run properties for this level.
    pub default_run_properties: Option<DefaultRunProperties>,
    /// `@hangingPunct`: whether closing punctuation may hang past the
    /// column (see [`ParagraphProperties::hanging_punctuation`]).
    pub hanging_punctuation: Option<bool>,
    /// `@latinLnBrk`: whether a line may break inside a word (see
    /// [`ParagraphProperties::latin_line_break`]).
    pub latin_line_break: Option<bool>,
    /// `@eaLnBrk`: whether a line may break between two East Asian
    /// characters (see [`ParagraphProperties::east_asian_line_break`]).
    pub east_asian_line_break: Option<bool>,
}

/// `<a:lstStyle>` / `<p:defaultTextStyle>`: paragraph defaults plus 9
/// indent-level entries (`lvl1pPr` … `lvl9pPr`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DefaultTextStyle {
    /// `<a:defPPr>`, as written. PowerPoint applies it at no level
    /// (`testing/powerpoint-probes/list-style-default`).
    pub default_paragraph: Option<DefaultParagraphLevelProperties>,
    /// 9 entries for indent levels 1-9 (`lvl1pPr` is index 0). Each is
    /// `Option` because the source XML may omit individual levels.
    pub levels: Vec<Option<DefaultParagraphLevelProperties>>,
}

/// `<p:txStyles>` block on a slide master: three style stacks for the three
/// placeholder roles.
//
// All three field names end in "_style" because the OOXML elements are
// named `titleStyle` / `bodyStyle` / `otherStyle`. Keeping the suffix
// preserves the source-XML mapping at the cost of triggering this lint.
#[allow(clippy::struct_field_names)]
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TxStyles {
    /// `<p:titleStyle>`.
    pub title_style: Option<DefaultTextStyle>,
    /// `<p:bodyStyle>`.
    pub body_style: Option<DefaultTextStyle>,
    /// `<p:otherStyle>`.
    pub other_style: Option<DefaultTextStyle>,
}

/// Per-placeholder style data, used during slide-layout / slide-master
/// inheritance.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PlaceholderStyleInfo {
    /// `<p:ph @type>` (e.g. `"title"`, `"body"`, `"sldNum"`).
    pub placeholder_type: String,
    /// `<p:ph @idx>`.
    pub placeholder_idx: Option<u32>,
    /// `<a:lstStyle>` block carried by this placeholder shape.
    pub lst_style: Option<DefaultTextStyle>,
    /// `<a:bodyPr>` attributes that the layout / master placeholder
    /// **explicitly set**. Each field is `Some(value)` only when the
    /// layout shape's bodyPr carried that attribute literally. Empty
    /// or absent attributes stay `None` so the slide's own bodyPr
    /// (which already filled in spec defaults) wins. This is the
    /// inheritance carrier the spec's "ancestor of the same type"
    /// resolution chain (MS-OE376 §5.1.5.1.1) walks.
    pub body_properties: Option<PlaceholderBodyPr>,
}

/// Sparse `<a:bodyPr>` representation used for layout/master inheritance.
/// Every field is `Option`: `Some(value)` means the source XML carried
/// that attribute explicitly, `None` means inherit from the next chain
/// level. This contrasts with [`BodyProperties`] which holds the fully
/// resolved values used by the renderer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceholderBodyPr {
    /// `<a:bodyPr @anchor>`.
    pub anchor: Option<VerticalAnchor>,
    /// `<a:bodyPr @lIns>` (EMU).
    pub margin_left: Option<Emu>,
    /// `<a:bodyPr @rIns>`.
    pub margin_right: Option<Emu>,
    /// `<a:bodyPr @tIns>`.
    pub margin_top: Option<Emu>,
    /// `<a:bodyPr @bIns>`.
    pub margin_bottom: Option<Emu>,
    /// `<a:bodyPr @wrap>`.
    pub wrap: Option<WrapMode>,
    /// `<a:bodyPr @vert>`.
    pub vert: Option<TextVerticalType>,
    /// `<a:bodyPr @numCol>`.
    pub num_col: Option<u32>,
    /// `<a:bodyPr @spcFirstLastPara>`.
    pub spc_first_last_para: Option<bool>,
    /// `<a:bodyPr @compatLnSpc>`.
    pub compat_ln_spc: Option<bool>,
    /// `<a:bodyPr><a:normAutofit/>` / `<a:spAutoFit/>` selection. `None`
    /// means slide didn't author either child element, so inherit from
    /// the layout / master placeholder. Coupled with [`Self::font_scale`]
    /// and [`Self::ln_spc_reduction`] which originate from the same
    /// `<a:normAutofit>` attributes.
    pub auto_fit: Option<AutoFit>,
    /// `<a:normAutofit @fontScale>` (1.0 default per OOXML).
    pub font_scale: Option<f64>,
    /// `<a:normAutofit @lnSpcReduction>` (0.0 default per OOXML).
    pub ln_spc_reduction: Option<f64>,
    /// `<a:bodyPr @rot>`, in degrees.
    pub rotation: Option<f64>,
    /// `<a:bodyPr @upright>`.
    pub upright: Option<bool>,
    /// `<a:bodyPr @horzOverflow>`.
    pub horizontal_overflow: Option<HorizontalOverflow>,
    /// `<a:bodyPr @vertOverflow>`.
    pub vertical_overflow: Option<VerticalOverflow>,
}

impl Default for SpacingValue {
    fn default() -> Self {
        Self::Pts {
            value: HundredthPt::new(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::str::FromStr;

    #[test]
    fn underline_defaults_to_none_and_none_is_not_drawn() {
        assert_eq!(UnderlineType::default(), UnderlineType::None);
        assert_eq!(RunProperties::default().underline, None);
        assert!(!UnderlineType::None.is_drawn());
    }

    #[test]
    fn every_underline_kind_but_none_is_drawn() {
        assert_eq!(UnderlineType::ALL.len(), 18);
        let drawn = UnderlineType::ALL
            .iter()
            .filter(|kind| kind.is_drawn())
            .count();
        assert_eq!(drawn, 17);
    }

    #[test]
    fn underline_tokens_round_trip() {
        for &kind in UnderlineType::ALL {
            assert_eq!(UnderlineType::from_str(kind.as_str()).unwrap(), kind);
        }
        assert_eq!(
            UnderlineType::from_str("sng").unwrap(),
            UnderlineType::Single
        );
        assert_eq!(
            UnderlineType::from_str("wavyDbl").unwrap(),
            UnderlineType::WavyDouble
        );
        let err = UnderlineType::from_str("thick").unwrap_err();
        assert_eq!(err.kind, "ST_TextUnderlineType");
    }

    #[test]
    fn new_run_and_paragraph_fields_default_to_absent() {
        let run = RunProperties::default();
        assert_eq!(run.math, None);
        assert!(!ParagraphProperties::default().rtl);
    }
}

/// `<p:kinsoku>`: the characters the author forbade at the start or end of a line.
///
/// `lang` names the East Asian language the sets apply to (ECMA-376 Part 1 §19.2.1.17):
/// runs in that language break on these sets and runs in the other CJK languages keep
/// the default tables, Hangul, Japanese, Simplified and Traditional Chinese told apart
/// by one rule. An element with no `lang` governs every run.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct KinsokuSets {
    /// `@lang`: the language tag the author set the sets up for, as the file writes it.
    pub lang: Option<String>,
    /// `@invalStChars`: no character of this string may open a line.
    pub no_start_chars: String,
    /// `@invalEndChars`: no character of this string may close a line.
    pub no_end_chars: String,
}
