//! Default text styles and placeholder styles.

use super::*;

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
