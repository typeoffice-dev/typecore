//! Text bodies, body properties and paragraph alignment.

use super::*;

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
    /// `<a:bodyPr @fromWordArt>`: the text is sized to fill its warp. A warp running text
    /// along a path then draws it at the size that makes the longest line span its path,
    /// smaller or larger; a warp stretching lines between paths draws the same either way.
    pub from_word_art: bool,
}

impl TextWarp {
    /// A warp at the preset's default adjust values.
    #[must_use]
    pub fn preset(name: &str) -> Self {
        Self {
            preset: name.to_owned(),
            adjust_values: BTreeMap::new(),
            from_word_art: false,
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
    /// Whether every line is set by its face's own line
    /// ([`crate::text_measurer::FaceExtents::face_line`]) rather than 1.2 of
    /// its size: the line's height, the part below its baseline and the
    /// percent its line spacing and paragraph spacing take.
    ///
    /// No file states it. The renderer sets it for the text of a diagram's
    /// drawing (`dsp:drawing`), which PowerPoint 16.114 sets so where a text
    /// box holding the same body takes 1.2 of the size
    /// (`testing/powerpoint-probes/smartart-lines`).
    pub face_lines: bool,
    /// `<a:bodyPr @forceAA>`: the text is drawn as shapes. PowerPoint 16.114 draws the same
    /// pixels with or without it and writes the glyphs of such a body to a PDF as outlines
    /// alone, with no text a reader can select (`testing/powerpoint-probes/text-gaps`,
    /// `wordart-flags`).
    pub force_aa: bool,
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
            face_lines: false,
            force_aa: false,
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
    /// `WordArt` vertical, its columns running right to left.
    WordArtVertRtl,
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

/// `<a:pPr @algn>` (paragraph alignment): every value of `ST_TextAlignType`
/// (ECMA-376 Part 1, 20.1.10.59).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ParagraphAlignment {
    /// Left.
    L,
    /// Center.
    Ctr,
    /// Right.
    R,
    /// Justify: every line but the paragraph's last fills its column.
    Just,
    /// Justify low: as [`Self::Just`], the words of an Arabic line drawn out
    /// by kashidas as well.
    JustLow,
    /// Distribute: every line fills its column, letter by letter.
    Dist,
    /// Distribute Thai: as [`Self::JustLow`], a line of Thai alone letter by
    /// letter.
    ThaiDist,
}

impl ParagraphAlignment {
    /// Whether the alignment spreads the lines of a paragraph over the width
    /// of their column. The lines it leaves as they are start where those of
    /// a paragraph stating no alignment do.
    #[must_use]
    pub fn spreads(self) -> bool {
        match self {
            Self::Just | Self::JustLow | Self::Dist | Self::ThaiDist => true,
            Self::L | Self::Ctr | Self::R => false,
        }
    }
}

/// `<a:pPr @algn>` for [`DefaultParagraphLevelProperties`]: the same set as
/// [`ParagraphAlignment`], kept as a distinct alias so the two attributes'
/// types don't merge silently if one of them grows a variant the other
/// doesn't have.
pub use self::ParagraphAlignment as DefaultParagraphAlignment;
