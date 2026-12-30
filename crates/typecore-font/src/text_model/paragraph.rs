//! Paragraph properties, bullets and tab stops.

use std::sync::Arc;

use super::*;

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
    /// `１．`, `２．`, ... (full-width digits and period).
    ArabicDbPeriod,
    /// `１`, `２`, ... (full-width digits).
    ArabicDbPlain,
    /// `一.`, `十一.`, `二十.`, ... (Simplified Chinese numerals).
    Ea1ChsPeriod,
    /// `一`, `十一`, `二十`, ...
    Ea1ChsPlain,
    /// `一.`, `十一.`, `二○.`, ... (Traditional Chinese numerals).
    Ea1ChtPeriod,
    /// `一`, `十一`, `二○`, ...
    Ea1ChtPlain,
    /// `一．`, `一○．`, ... (Japanese numerals, full-width period).
    Ea1JpnChsDbPeriod,
    /// `一`, `一○`, ... (Japanese and Korean numerals).
    Ea1JpnKorPlain,
    /// `一.`, `一○.`, ...
    Ea1JpnKorPeriod,
    /// `أ-`, `ب-`, ... (Arabic letters in alphabetical order).
    Arabic1Minus,
    /// `أ-`, `ب-`, `ج-`, ... (Arabic letters in abjad order).
    Arabic2Minus,
    /// `א-`, `ב-`, ... (Hebrew letters).
    Hebrew2Minus,
    /// `ก.`, `ข.`, ... (Thai letters).
    ThaiAlphaPeriod,
    /// `ก)`, `ข)`, ...
    ThaiAlphaParenR,
    /// `(ก)`, `(ข)`, ...
    ThaiAlphaParenBoth,
    /// `๑.`, `๒.`, ... (Thai digits).
    ThaiNumPeriod,
    /// `๑)`, `๒)`, ...
    ThaiNumParenR,
    /// `(๑)`, `(๒)`, ...
    ThaiNumParenBoth,
    /// `अ.`, `आ.`, ... (Devanagari vowels).
    HindiAlphaPeriod,
    /// `१.`, `२.`, ... (Devanagari digits).
    HindiNumPeriod,
    /// `१)`, `२)`, ...
    HindiNumParenR,
    /// `क.`, `ख.`, ... (Devanagari consonants).
    HindiAlpha1Period,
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
        /// points at, shared by every paragraph that takes the bullet.
        bytes: Arc<[u8]>,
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
    /// list styles state no `hangingPunct` at all. A paragraph aligned
    /// [`ParagraphAlignment::JustLow`] or [`ParagraphAlignment::ThaiDist`]
    /// hangs none.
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

impl Default for SpacingValue {
    fn default() -> Self {
        Self::Pts {
            value: HundredthPt::new(0),
        }
    }
}
