//! Shaping: the glyphs a face draws for a string, with their advances
//! and offsets, from the face's own `GSUB` and `GPOS` tables.
//!
//! A character is not a glyph. Arabic letters take one of four forms by
//! their neighbours, an Indic syllable reorders its vowel sign in front
//! of its consonant, two Latin letters become one ligature, and a pair
//! kerns. Reading the `cmap` character by character draws none of that,
//! which is what the renderer did: every Arabic letter isolated, every
//! Devanagari sign after its consonant. Everything that measures or
//! draws a run comes through [`shape`] instead, so a line is sized and
//! drawn from one glyph sequence.
//!
//! The direction comes from the text's own script: an Arabic or Hebrew
//! segment shapes right to left and its glyphs come back in visual
//! order. Which order the *segments* of a mixed line take is bidi, in
//! [`crate::bidi`]; this module never sees more than one segment.

use rustybuzz::{Direction, Feature, GlyphBuffer, UnicodeBuffer, script};
use ttf_parser::{GlyphId, Tag};

use crate::text_model::RunProperties;

use crate::opentype::FontFace;
use crate::shaper::PlanKey;

/// One glyph of a shaped string, in font units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapedGlyph {
    /// The glyph, `0` for a character the face does not carry.
    pub glyph: GlyphId,
    /// The byte index into the shaped string of the character this
    /// glyph starts, or shares with the glyphs of the same cluster.
    pub cluster: u32,
    /// How far the pen moves after this glyph.
    pub x_advance: i32,
    /// Where the glyph is drawn relative to the pen, horizontally: a
    /// mark placed over its base, a kerned pair pulled together.
    pub x_offset: i32,
    /// The same, vertically, positive upward.
    pub y_offset: i32,
    /// How far the pen moves down a vertical line after this glyph,
    /// positive downward; `0` for a glyph shaped in a horizontal line.
    pub y_advance: i32,
    /// The part of `x_advance` the shaper's positioning added to the
    /// glyph's own `hmtx` advance: a kerned pair's adjustment, in font
    /// units. `0` where the advance is the glyph's own, is zero, or was
    /// replaced, and on a vertical line.
    pub kerning: i32,
}

/// How far a character the face carries no glyph for steps.
///
/// A knob rather than a rule, so a sweep can measure the two against
/// each other on one tree; the default is what drawing and measuring
/// did before the knob existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingGlyphAdvance {
    /// The face's own `.notdef` advance, glyph 0's `hmtx` entry, which
    /// is the width of the box drawn in the character's place;
    /// [`crate::text_path::MISSING_GLYPH_ADVANCE_EM`] of the em when the
    /// face states none.
    #[default]
    Face,
    /// [`crate::text_path::MISSING_GLYPH_ADVANCE_EM`] of the em for every
    /// face, whether or not it states an advance for glyph 0.
    Constant,
}

/// When a run is kerned.
///
/// A knob rather than a rule; the default is the deck's own word.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum KernThreshold {
    /// At or above the size `<a:rPr @kern>` names, never for a run
    /// without the attribute and never at `kern="0"`, which is what
    /// `PowerPoint` does: on the kerning probes a run stating `kern="0"`
    /// was set unkerned at 10, 14 and 24 pt alike. A run whose chain
    /// names no threshold takes the one its presentation's styles give it
    /// when it is parsed.
    #[default]
    Deck,
    /// At or above this size in points, whatever the run says.
    AtOrAbove(f64),
    /// Never.
    Never,
}

impl KernThreshold {
    /// Whether a run with `props` at `font_size_pt` is kerned.
    #[must_use]
    pub fn applies(self, props: &RunProperties, font_size_pt: f64) -> bool {
        match self {
            Self::Deck => props.kern.is_some_and(|threshold| {
                let points = threshold.to_points().raw();
                points > 0.0 && font_size_pt >= points
            }),
            Self::AtOrAbove(points) => font_size_pt >= points,
            Self::Never => false,
        }
    }
}

/// What a caller decides about a run before it is shaped.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShapeOptions {
    /// Whether the face's kerning applies. PowerPoint kerns a run only
    /// at or above the size `<a:rPr @kern>` names, and a run without
    /// the attribute is never kerned, so the feature is a decision of
    /// the run and not of the face.
    pub kern: bool,
    /// Whether the text stands upright in a vertical line
    /// (`vert="eaVert"`). The face's vertical forms (`vert`, `vrt2`:
    /// a bracket turned, a full stop moved to the top right corner)
    /// substitute, and each glyph advances by its `vmtx` entry down the
    /// line rather than by its width along a horizontal one.
    pub upright: bool,
    /// How far a character the face lacks steps.
    pub missing_glyph: MissingGlyphAdvance,
}

impl ShapeOptions {
    /// The options a run with `props` shapes with at `font_size_pt`:
    /// kerning at or above the size `<a:rPr @kern>` names, never
    /// without the attribute.
    #[must_use]
    pub fn for_run(props: &RunProperties, font_size_pt: f64) -> Self {
        Self::for_run_with(
            props,
            font_size_pt,
            KernThreshold::Deck,
            MissingGlyphAdvance::Face,
        )
    }

    /// [`Self::for_run`] with the kerning decided by `kern` and the
    /// missing glyph stepped by `missing_glyph`.
    #[must_use]
    pub fn for_run_with(
        props: &RunProperties,
        font_size_pt: f64,
        kern: KernThreshold,
        missing_glyph: MissingGlyphAdvance,
    ) -> Self {
        Self {
            kern: kern.applies(props, font_size_pt),
            upright: false,
            missing_glyph,
        }
    }

    /// The options a character standing upright in a vertical line
    /// shapes with: no kerning, because each character is its own
    /// cell, and the vertical forms on.
    #[must_use]
    pub const fn upright() -> Self {
        Self {
            kern: false,
            upright: true,
            missing_glyph: MissingGlyphAdvance::Face,
        }
    }
}

/// The glyphs `face` draws for `text`, in the order they are drawn.
///
/// `text` is one segment of one script, which is what the renderer and
/// the measurer both hand over; the direction and script are read from
/// it. Ligatures, contextual forms, mark placement and reordering come
/// from the face's tables; kerning does when `options.kern` says so. A
/// character the face lacks comes back as glyph `0` with that glyph's
/// own advance, which is the width [`FontFace::missing_glyph_advance`]
/// answers, so the `.notdef` drawn for it is stepped over exactly.
#[must_use]
pub fn shape(face: &FontFace, text: &str, options: ShapeOptions) -> Vec<ShapedGlyph> {
    shape_with_context(face, text, 0..text.len(), options)
}

/// [`shape`] over `text[range]`, the text on either side of the range
/// read as context and not shaped.
///
/// A segment drawn from two faces is shaped a piece at a time, one per
/// face ([`crate::fallback`]), and a piece still has neighbours: an
/// Arabic letter joins the letter before it, an Indic sign reorders
/// around its consonant. The context lets the face's tables see them,
/// so a piece takes the forms it takes inside the whole segment. The
/// direction is read from the whole of `text`, since a piece of
/// neutral characters inside a right-to-left segment says nothing of
/// its own. Clusters are byte indices into the piece, `range.start`
/// being `0`.
///
/// A range that is not on character boundaries of `text` shapes
/// nothing.
#[must_use]
pub fn shape_with_context(
    face: &FontFace,
    text: &str,
    range: std::ops::Range<usize>,
    options: ShapeOptions,
) -> Vec<ShapedGlyph> {
    // The face's shaper is made once and kept with it (`crate::shaper`):
    // making one per string was nearly all of what shaping cost.
    let Some(shaper) = face.shaper() else {
        return Vec::new();
    };
    shaped_by(face, text, range, options, |features, mut buffer| {
        // `rustybuzz::shape` is a plan made from the buffer's guessed
        // properties and the features, then `shape_with_plan`; the plan
        // is kept per key. The guess never sets the unknown script, so a
        // buffer reading as unknown is one whose script was left unset.
        buffer.guess_segment_properties();
        let key = PlanKey::new(
            buffer.direction(),
            Some(buffer.script()).filter(|s| *s != script::UNKNOWN),
            buffer.language(),
            features,
        );
        let plan = face.shape_plan(shaper, key, features);
        rustybuzz::shape_with_plan(shaper, &plan, buffer)
    })
}

/// Whether [`shape`] lays `text` out right to left: its glyphs then come
/// in visual order, the last character's first. The direction is the one
/// the shaper reads from the text's own script, an Arabic or a Hebrew
/// segment running right to left.
#[must_use]
pub fn shapes_right_to_left(text: &str) -> bool {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    buffer.direction() == Direction::RightToLeft
}

/// [`shape_with_context`] with the buffer and the features it makes
/// shaped by `shape`, which is handed both and answers the glyphs.
fn shaped_by(
    face: &FontFace,
    text: &str,
    range: std::ops::Range<usize>,
    options: ShapeOptions,
    shape: impl FnOnce(&[Feature], UnicodeBuffer) -> GlyphBuffer,
) -> Vec<ShapedGlyph> {
    let (Some(before), Some(piece), Some(after)) = (
        text.get(..range.start),
        text.get(range.clone()),
        text.get(range.end..),
    ) else {
        return Vec::new();
    };
    if piece.is_empty() {
        return Vec::new();
    }
    let mut buffer = UnicodeBuffer::new();
    // A whole segment has no context and sets none, so it shapes
    // exactly as it always has.
    if !before.is_empty() {
        buffer.set_pre_context(before);
    }
    buffer.push_str(piece);
    if !after.is_empty() {
        buffer.set_post_context(after);
    }
    buffer.guess_segment_properties();
    if piece.len() != text.len() && !options.upright {
        buffer.set_direction(direction_of(text));
    }
    if options.upright {
        // Set after the guess, which reads the direction off the script
        // and would put a Hangul column back on a horizontal line.
        buffer.set_direction(Direction::TopToBottom);
    }
    // Kerning is turned off over the text's own byte range and never as
    // a global feature. rustybuzz's `kern`-table driver reverses a
    // right-to-left buffer before a subtable, skips the subtable when no
    // kerning was requested, and skips the reverse-back with it
    // (`hb/kerning.rs`, 0.20.1), so a global `kern=0` on a face with a
    // legacy `kern` table and no `GPOS` kerning for the script handed
    // back an Arabic run in logical order and it drew mirrored. A bounded
    // feature keeps the request and turns the pairs off glyph by glyph.
    let mut features = if options.kern {
        Vec::new()
    } else {
        vec![Feature::new(Tag::from_bytes(b"kern"), 0, 0..piece.len())]
    };
    if optional_ligatures_off(buffer.script()) {
        features.push(Feature::new(Tag::from_bytes(b"liga"), 0, 0..piece.len()));
        features.push(Feature::new(Tag::from_bytes(b"clig"), 0, 0..piece.len()));
    }
    let shaped = shape(&features, buffer);
    let infos = shaped.glyph_infos();
    let positions = shaped.glyph_positions();
    // The face's own `.notdef` advance is what the shaper already gave
    // glyph 0, so `Face` leaves the advance as shaped; `Constant`
    // replaces it with the fixed share of the em.
    // The glyphs' own advances, read where the shaped ones may differ
    // from them, so a kerned pair's adjustment is told from the advance.
    let own_advances = face.shaper().filter(|_| !options.upright);
    let constant_missing = match options.missing_glyph {
        MissingGlyphAdvance::Face => None,
        MissingGlyphAdvance::Constant => Some(
            (f64::from(face.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM).round()
                as i32,
        ),
    };
    infos
        .iter()
        .zip(positions)
        .enumerate()
        .map(|(at, (info, pos))| {
            let glyph = GlyphId(u16::try_from(info.glyph_id).unwrap_or(0));
            let x_advance = match (glyph, constant_missing, options.upright) {
                (GlyphId(0), Some(constant), false) => constant,
                _ => pos.x_advance,
            };
            let kerning = match own_advances {
                Some(tables) if x_advance == pos.x_advance && x_advance != 0 => tables
                    .glyph_hor_advance(glyph)
                    .map_or(0, |own| x_advance - i32::from(own)),
                _ => 0,
            };
            // HarfBuzz reports the pen's move down a vertical line as a
            // negative y advance; here down is positive.
            let shaped_y_advance = -pos.y_advance;
            let alone = infos
                .get(at.wrapping_sub(1))
                .is_none_or(|i| i.cluster != info.cluster)
                && infos.get(at + 1).is_none_or(|i| i.cluster != info.cluster);
            let y_advance = if options.upright && alone {
                nominal_cell(face, piece, info.cluster, glyph).unwrap_or(shaped_y_advance)
            } else {
                shaped_y_advance
            };
            ShapedGlyph {
                glyph,
                cluster: info.cluster,
                x_advance,
                x_offset: pos.x_offset,
                y_offset: pos.y_offset,
                y_advance,
                kerning,
            }
        })
        .collect()
}

/// How far an upright character's cell steps down a vertical line when
/// the face's `vert` feature drew it as another glyph: the `vmtx`
/// advance of the character's own glyph, not of the vertical form.
///
/// Measured in PowerPoint 16.113 for Mac (the vertical probe, slide 8):
/// Malgun Gothic gives `「` 1.0625 em down the column and its vertical
/// form 0.5 em, `、` 1.0625 and 0.273, `。` 1.0625 and 0.195, and
/// PowerPoint steps every one of them by 1.0625 em, the step of the
/// ideographs beside them, while drawing the vertical form. Yu Gothic,
/// Microsoft YaHei, Microsoft JhengHei, Batang and Gulim give both
/// glyphs the same advance, so the rule reads the same in all four
/// scripts (CJK equality: Jpan, Hang, Hans and Hant faces in the probe).
///
/// `None` keeps the shaped advance: a cluster of more than one
/// character, a glyph the shaper did not substitute, or a face with no
/// vertical metrics for the character's glyph.
fn nominal_cell(face: &FontFace, piece: &str, cluster: u32, drawn: GlyphId) -> Option<i32> {
    let start = usize::try_from(cluster).ok()?;
    let ch = piece.get(start..)?.chars().next()?;
    let nominal = face.glyph_index(ch)?;
    if nominal == drawn {
        return None;
    }
    face.face().glyph_ver_advance(nominal).map(i32::from)
}

/// The direction `text` shapes in, read from its script: right to left
/// for Arabic, Hebrew and the other right-to-left scripts, left to
/// right otherwise.
#[must_use]
pub fn direction_of(text: &str) -> Direction {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    buffer.direction()
}

/// The step between the advances PowerPoint lays glyphs out at, in px:
/// an eighth of a point.
///
/// Measured in PowerPoint 16.113 for Mac from the glyph origins of its PDF
/// export: every advance lands on the nearest eighth of a point (Arial
/// 16 pt: `hmtx` 4.445 pt set at 4.5, 3.555 at 3.5, 8.898 at 8.875;
/// Calibri 16 pt: 8.406 at 8.375, 7.961 at 8.0; Malgun Gothic 12 pt:
/// 6.609 at 6.625, 9.164 at 9.125, 11.402 at 11.375; Yu Gothic,
/// Microsoft YaHei and Microsoft JhengHei 12 pt ideographs at 12.0). A
/// line of Latin summed from exact advances runs about half a percent
/// wider than PowerPoint's and breaks a word earlier.
///
/// A kerned pair's adjustment is added to the snapped advance as it is,
/// off the grid: Calibri 24 pt `ra`, `et` and `at` (kerned -42, -11 and
/// -19 units) step 7.879, 11.864 and 11.287 pt in PowerPoint's export,
/// the snapped 8.375, 12.0 and 11.5 less the exact 0.492, 0.129 and
/// 0.223 (vertical probe, slide 10), and `AVATAR To Te Ty Wa Yo VA LT`
/// lands within 0.08 pt of PowerPoint's glyphs where snapping the kerned
/// advance strays 0.3 pt (kerning probe, slide 1).
pub const ADVANCE_GRID_PX: f64 = 96.0 / 72.0 / 8.0;

/// A glyph's advance as PowerPoint lays it out: `glyph`'s own advance at
/// `scale` px per font unit on the nearest step of [`ADVANCE_GRID_PX`],
/// and its kerning ([`ShapedGlyph::kerning`]) added exactly. Every path
/// that measures or places glyphs along a line (wrapping, per-character
/// boxes, path-mode outlines, the PDF text layer) steps the pen by this,
/// so none can disagree.
#[must_use]
pub fn glyph_advance_px(glyph: &ShapedGlyph, scale: f64) -> f64 {
    let kerning = f64::from(glyph.kerning) * scale;
    snap_advance_px(f64::from(glyph.x_advance) * scale - kerning) + kerning
}

/// How far `<a:rPr @spc>` moves the pen past a character whose own
/// advance is `advance_px`, for a run tracked by `tracking_px` per
/// character: the tracking, except that the character's whole step never
/// goes below zero. PowerPoint 16.113 for Mac, `WiWiW` in Calibri 40 pt:
/// at `spc="-1000"` each `W` (35.6 pt) steps 25.6 and each `i` (9.16 pt)
/// steps 0, so `i` and the `W` after it start at one x; at `-4000` and
/// below every character starts where the first did. The step is taken
/// once per cluster, from the advance of the cluster's glyphs together,
/// by every path that places or measures tracked text.
#[must_use]
pub fn tracking_step_px(advance_px: f64, tracking_px: f64) -> f64 {
    tracking_px.max(-advance_px)
}

/// A character's advance with its tracking ([`tracking_step_px`]): never
/// below zero.
#[must_use]
pub fn tracked_advance_px(advance_px: f64, tracking_px: f64) -> f64 {
    advance_px + tracking_step_px(advance_px, tracking_px)
}

/// `px` on the nearest step of [`ADVANCE_GRID_PX`]: where PowerPoint puts
/// an advance of that width.
#[must_use]
pub fn snap_advance_px(px: f64) -> f64 {
    (px / ADVANCE_GRID_PX).round() * ADVANCE_GRID_PX
}

/// The width of `text` shaped in `face` at `font_size_pt`, in px: its
/// glyphs' advances, each laid out as [`glyph_advance_px`] lays it.
#[must_use]
pub fn shaped_advance_px(
    face: &FontFace,
    text: &str,
    options: ShapeOptions,
    font_size_pt: f64,
) -> f64 {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return 0.0;
    }
    let scale = font_size_pt * (96.0 / 72.0) / upem;
    shape(face, text, options)
        .iter()
        .map(|glyph| glyph_advance_px(glyph, scale))
        .sum()
}

/// The advance of `text` in `face`, in font units: the sum of its
/// shaped glyphs' advances.
#[must_use]
pub fn shaped_advance(face: &FontFace, text: &str, options: ShapeOptions) -> i64 {
    shape(face, text, options)
        .iter()
        .map(|g| i64::from(g.x_advance))
        .sum()
}

/// How far a vertical line advances past `text` standing upright in
/// `face`, in font units: the sum of its glyphs' vertical advances.
#[must_use]
pub fn upright_advance(face: &FontFace, text: &str) -> i64 {
    shape(face, text, ShapeOptions::upright())
        .iter()
        .map(|g| i64::from(g.y_advance))
        .sum()
}

/// Whether a run in `script` is shaped with its optional ligatures off.
///
/// PowerPoint draws Latin, Greek and Cyrillic text without the `liga`
/// and `clig` substitutions: measured in PowerPoint 16.113 for Mac,
/// `fit tt ffi office attitude` set in Calibri, Cambria, Candara, Aptos
/// and eighteen other faces comes out one glyph per character, while
/// the shaper's defaults turn `ti`, `tt` and `ffi` into single glyphs.
/// Scripts whose joining forms depend on those features (Arabic,
/// the Indic scripts) keep the shaper's defaults.
fn optional_ligatures_off(script: rustybuzz::Script) -> bool {
    script == script::LATIN || script == script::GREEK || script == script::CYRILLIC
}

#[cfg(test)]
mod tests {
    /// Advances in font units of 2048-unit faces, and the point advance
    /// PowerPoint 16.113 for Mac set each at, read from the glyph origins
    /// of its PDF export. CJK equality: an ideograph or syllable of a
    /// Japanese, Korean, Simplified and Traditional Chinese face each.
    const MEASURED: &[(&str, i32, f64, f64)] = &[
        ("Arial space", 569, 16.0, 4.5),
        ("Arial i", 455, 16.0, 3.5),
        ("Arial a", 1139, 16.0, 8.875),
        ("Calibri n", 1076, 16.0, 8.375),
        ("Calibri e", 1019, 16.0, 8.0),
        ("Malgun Gothic 0", 1128, 12.0, 6.625),
        ("Malgun Gothic won sign", 1564, 12.0, 9.125),
        ("Malgun Gothic degree Celsius", 1946, 12.0, 11.375),
        ("Malgun Gothic Hangul (Hang)", 2048, 12.0, 12.0),
        ("Yu Gothic kana (Jpan)", 2048, 12.0, 12.0),
        ("Microsoft YaHei Han (Hans)", 2048, 12.0, 12.0),
        ("Microsoft JhengHei Han (Hant)", 2048, 12.0, 12.0),
    ];

    /// Arabic and Hebrew run right to left; Latin, the four CJK scripts
    /// and digits alone do not.
    #[test]
    fn arabic_and_hebrew_shape_right_to_left() {
        assert!(super::shapes_right_to_left("مرحبا"));
        assert!(super::shapes_right_to_left("שלום"));
        for ltr in ["Hello", "한국어", "日本語", "中文", "漢字", "123"] {
            assert!(!super::shapes_right_to_left(ltr), "{ltr}");
        }
    }

    #[test]
    fn a_glyph_advances_on_powerpoints_eighth_of_a_point_grid() {
        for (what, units, size_pt, expected_pt) in MEASURED {
            let glyph = ShapedGlyph {
                glyph: GlyphId(1),
                cluster: 0,
                x_advance: *units,
                x_offset: 0,
                y_offset: 0,
                y_advance: 0,
                kerning: 0,
            };
            let scale = size_pt * (96.0 / 72.0) / 2048.0;
            let px = glyph_advance_px(&glyph, scale);
            assert!(
                (px * 72.0 / 96.0 - expected_pt).abs() < 1e-9,
                "{what}: {} pt, PowerPoint set {expected_pt} pt",
                px * 72.0 / 96.0
            );
        }
    }

    use super::*;

    fn load_dejavu() -> FontFace {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf");
        FontFace::from_bytes(bytes, 0).expect("parse DejaVuSans.ttf")
    }

    /// Latin, Greek and Cyrillic text shapes one glyph per character, as
    /// PowerPoint draws it: DejaVu Sans carries `fi` and `ffi` ligatures
    /// that the shaper's defaults would form. Arabic keeps its joining
    /// forms, so lam-alef still becomes one glyph.
    #[test]
    fn optional_ligatures_are_off_for_latin_and_on_for_arabic() {
        let face = load_dejavu();
        for text in ["office fit", "\u{3bf}ffi", "\u{444}fi"] {
            let glyphs = shape(&face, text, ShapeOptions::default());
            assert_eq!(glyphs.len(), text.chars().count(), "{text}");
        }
        let glyphs = shape(&face, "\u{644}\u{627}", ShapeOptions::default());
        assert_eq!(glyphs.len(), 1, "lam-alef joins");
    }

    /// Without kerning the shaped advance of a Latin string is the sum
    /// of its characters' `hmtx` advances: shaping adds nothing the face
    /// does not state.
    #[test]
    fn an_unkerned_latin_string_advances_by_its_hmtx_widths() {
        let face = load_dejavu();
        let text = "Readable";
        let plain: i64 = text
            .chars()
            .map(|c| i64::from(face.char_hor_advance(c).expect("in DejaVu")))
            .sum();
        assert_eq!(
            shaped_advance(
                &face,
                text,
                ShapeOptions {
                    kern: false,
                    ..ShapeOptions::default()
                }
            ),
            plain
        );
    }

    /// A kerned pair shapes narrower than its plain advances by the
    /// face's own kern value, and only when the run asks for kerning.
    #[test]
    fn a_kerned_pair_closes_by_the_faces_kern_value() {
        let face = load_dejavu();
        let plain = shaped_advance(
            &face,
            "AV",
            ShapeOptions {
                kern: false,
                ..ShapeOptions::default()
            },
        );
        let kerned = shaped_advance(
            &face,
            "AV",
            ShapeOptions {
                kern: true,
                ..ShapeOptions::default()
            },
        );
        let inner = face.face();
        let a = inner.glyph_index('A').unwrap();
        let v = inner.glyph_index('V').unwrap();
        let kern = i64::from(face.kern_pair_adjustment(a, v));
        assert!(kern < 0, "DejaVu kerns A-V: {kern}");
        assert_eq!(kerned - plain, kern);
    }

    /// A kerned glyph carries its pair's adjustment apart from its own
    /// advance, and an unkerned one carries none.
    #[test]
    fn a_kerned_glyph_carries_its_adjustment_apart() {
        let face = load_dejavu();
        let inner = face.face();
        let a = inner.glyph_index('A').unwrap();
        let v = inner.glyph_index('V').unwrap();
        let kern = i32::from(face.kern_pair_adjustment(a, v));
        let own = i32::from(inner.glyph_hor_advance(a).unwrap());
        let kerned = shape(
            &face,
            "AV",
            ShapeOptions {
                kern: true,
                ..ShapeOptions::default()
            },
        );
        assert_eq!(kerned[0].kerning, kern);
        assert_eq!(kerned[0].x_advance, own + kern);
        assert_eq!(kerned[1].kerning, 0);
        let plain = shape(
            &face,
            "AV",
            ShapeOptions {
                kern: false,
                ..ShapeOptions::default()
            },
        );
        assert!(plain.iter().all(|g| g.kerning == 0));
    }

    /// A kerned glyph's own advance lands on the grid and its kerning is
    /// added exactly: Calibri 24 pt `r` (714 units) kerned -42 against `a`
    /// steps 8.375 - 0.4921875 pt, as PowerPoint's export shows 7.879
    /// (vertical probe, slide 10).
    #[test]
    fn a_kerned_advance_snaps_the_glyphs_own_advance_and_adds_the_kerning() {
        let glyph = ShapedGlyph {
            glyph: GlyphId(1),
            cluster: 0,
            x_advance: 714 - 42,
            x_offset: 0,
            y_offset: 0,
            y_advance: 0,
            kerning: -42,
        };
        let scale = 24.0 * (96.0 / 72.0) / 2048.0;
        let pt = glyph_advance_px(&glyph, scale) * 72.0 / 96.0;
        assert!((pt - (8.375 - 0.492_187_5)).abs() < 1e-9, "{pt}");
    }

    /// A character the face lacks comes back as glyph 0 with the width
    /// the measurer reserves and the `.notdef` drawn for it is stepped
    /// over: the two agree because both read the same advance.
    #[test]
    fn a_missing_character_is_glyph_zero_at_the_missing_glyph_advance() {
        let face = load_dejavu();
        let glyphs = shape(&face, "\u{AC00}", ShapeOptions::default());
        assert_eq!(glyphs.len(), 1);
        assert_eq!(glyphs[0].glyph, GlyphId(0));
        assert!(
            (f64::from(glyphs[0].x_advance) - face.missing_glyph_advance()).abs() < f64::EPSILON
        );
    }

    /// The knob at its default steps a missing character as the shaper
    /// did before the knob existed, and `Constant` steps it by the fixed
    /// share of the em whatever the face states for glyph 0.
    #[test]
    fn the_missing_glyph_advance_defaults_to_the_face_and_constant_is_the_ems_share() {
        let face = load_dejavu();
        let plain = shape(&face, "\u{AC00}", ShapeOptions::default());
        let explicit = shape(
            &face,
            "\u{AC00}",
            ShapeOptions {
                missing_glyph: MissingGlyphAdvance::Face,
                ..ShapeOptions::default()
            },
        );
        assert_eq!(plain, explicit, "the default is Face");
        assert_eq!(
            f64::from(plain[0].x_advance),
            face.missing_glyph_advance_by(MissingGlyphAdvance::Face)
        );
        let constant = shape(
            &face,
            "\u{AC00}",
            ShapeOptions {
                missing_glyph: MissingGlyphAdvance::Constant,
                ..ShapeOptions::default()
            },
        );
        let expected =
            (f64::from(face.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM).round();
        assert_eq!(f64::from(constant[0].x_advance), expected);
        assert_eq!(
            face.missing_glyph_advance_by(MissingGlyphAdvance::Constant),
            f64::from(face.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM
        );
        // DejaVu's own `.notdef` advance is the constant's origin, so the
        // two coincide on it; the bundled CJK face states 1.0 em for
        // glyph 0, and there the two policies differ.
        let cjk = load_noto_cjk();
        let own = shape(&cjk, "\u{0E01}", ShapeOptions::default());
        let fixed = shape(
            &cjk,
            "\u{0E01}",
            ShapeOptions {
                missing_glyph: MissingGlyphAdvance::Constant,
                ..ShapeOptions::default()
            },
        );
        assert_eq!(own[0].glyph, GlyphId(0));
        assert_eq!(f64::from(own[0].x_advance), cjk.missing_glyph_advance());
        assert_eq!(
            f64::from(fixed[0].x_advance),
            (f64::from(cjk.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM).round()
        );
        assert_ne!(own[0].x_advance, fixed[0].x_advance);
        let present = shape(
            &face,
            "A",
            ShapeOptions {
                missing_glyph: MissingGlyphAdvance::Constant,
                ..ShapeOptions::default()
            },
        );
        assert_eq!(
            present,
            shape(&face, "A", ShapeOptions::default()),
            "a character the face has is untouched by the policy"
        );
    }

    /// `kern="0"` turns kerning off at every size, as PowerPoint set the
    /// kerning probe's `kern="0"` lines at 10, 14 and 24 pt unkerned.
    #[test]
    fn a_zero_kern_threshold_never_kerns() {
        let zero = RunProperties {
            kern: Some(slideglance_units::HundredthPt::new(0)),
            ..RunProperties::default()
        };
        for size in [1.0, 10.0, 14.0, 24.0, 96.0] {
            assert!(
                !ShapeOptions::for_run(&zero, size).kern,
                "kerned at {size} pt"
            );
        }
    }

    /// `Deck` is the decision `for_run` made before the knob existed;
    /// `AtOrAbove` and `Never` override the deck's word.
    #[test]
    fn the_kern_threshold_defaults_to_the_decks_word() {
        let with_attr = RunProperties {
            kern: Some(slideglance_units::HundredthPt::new(1200)),
            ..RunProperties::default()
        };
        let without = RunProperties::default();
        for (props, size) in [(&with_attr, 12.0), (&with_attr, 11.0), (&without, 12.0)] {
            assert_eq!(
                ShapeOptions::for_run(props, size).kern,
                ShapeOptions::for_run_with(
                    props,
                    size,
                    KernThreshold::Deck,
                    MissingGlyphAdvance::Face
                )
                .kern,
                "Deck is for_run at {size}pt"
            );
            assert_eq!(
                ShapeOptions::for_run(props, size),
                ShapeOptions::for_run_with(
                    props,
                    size,
                    KernThreshold::default(),
                    MissingGlyphAdvance::default()
                ),
                "the defaults are for_run at {size}pt"
            );
        }
        assert!(ShapeOptions::for_run(&with_attr, 12.0).kern);
        assert!(!ShapeOptions::for_run(&with_attr, 11.0).kern);
        assert!(!ShapeOptions::for_run(&without, 12.0).kern);
        assert!(KernThreshold::AtOrAbove(12.0).applies(&without, 12.0));
        assert!(!KernThreshold::AtOrAbove(12.0).applies(&without, 11.0));
        assert!(!KernThreshold::Never.applies(&with_attr, 40.0));
    }

    fn load_noto_cjk() -> FontFace {
        let bytes = crate::test_fonts::read("NotoSansCJKkr-Regular.otf")
            .expect("NotoSansCJKkr-Regular.otf");
        FontFace::from_bytes(bytes, 0).expect("parse NotoSansCJKkr-Regular.otf")
    }

    /// A Hangul syllable standing upright advances the line by its
    /// `vmtx` entry, one em in the bundled CJK face, and not by the
    /// 920 units it is wide lying in a horizontal line.
    #[test]
    fn an_upright_hangul_syllable_advances_by_its_vertical_metric() {
        let face = load_noto_cjk();
        let wide = shaped_advance(&face, "\u{D55C}", ShapeOptions::default());
        assert_eq!(wide, 920, "the width lying down");
        assert_eq!(
            upright_advance(&face, "\u{D55C}"),
            1000,
            "the advance standing up"
        );
        let glyphs = shape(&face, "\u{D55C}", ShapeOptions::upright());
        assert_eq!(glyphs.len(), 1);
        assert_eq!(glyphs[0].y_advance, 1000);
        assert_eq!(
            glyphs[0].x_advance, 0,
            "an upright glyph moves the pen down, not along"
        );
    }

    /// An opening corner bracket standing upright takes its vertical
    /// form from the face's `vert` feature, a different glyph from the
    /// one it draws lying down.
    #[test]
    fn an_upright_bracket_takes_its_vertical_form() {
        let face = load_noto_cjk();
        let lying = shape(&face, "\u{300C}", ShapeOptions::default());
        let standing = shape(&face, "\u{300C}", ShapeOptions::upright());
        assert_eq!(lying.len(), 1);
        assert_eq!(standing.len(), 1);
        assert_ne!(lying[0].glyph, GlyphId(0));
        assert_ne!(
            lying[0].glyph, standing[0].glyph,
            "the vertical form is another glyph"
        );
        // A syllable has no vertical form and keeps its glyph.
        let syllable_lying = shape(&face, "\u{D55C}", ShapeOptions::default());
        let syllable_standing = shape(&face, "\u{D55C}", ShapeOptions::upright());
        assert_eq!(syllable_lying[0].glyph, syllable_standing[0].glyph);
    }

    /// A face with Arabic joining forms, a legacy `kern` table and no
    /// `GPOS`: the shape that sends the shaper down its `kern`-table
    /// path, as Arial does on macOS.
    fn load_arabic_kern() -> FontFace {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/SlideglanceTest-ArabicKern.ttf"
        ))
        .expect("SlideglanceTest-ArabicKern.ttf");
        FontFace::from_bytes(bytes, 0).expect("parse SlideglanceTest-ArabicKern.ttf")
    }

    /// An Arabic run that asked for no kerning still comes back in
    /// visual order on a face whose kerning is a legacy `kern` table:
    /// the clusters descend, and the letters carry their joining forms.
    /// The Latin pair on the same face stays unkerned when kerning is
    /// off and closes by the table's value when it is on.
    #[test]
    fn an_unkerned_arabic_run_on_a_kern_table_face_keeps_its_visual_order() {
        let face = load_arabic_kern();
        let text = "\u{0639}\u{0631}\u{0628}\u{064A}";
        for kern in [false, true] {
            let options = ShapeOptions {
                kern,
                ..ShapeOptions::default()
            };
            let clusters: Vec<u32> = shape(&face, text, options)
                .iter()
                .map(|g| g.cluster)
                .collect();
            assert_eq!(
                clusters,
                vec![6, 4, 2, 0],
                "kern: {kern}: the last letter is drawn first"
            );
        }
        let isolated: Vec<GlyphId> = text
            .chars()
            .map(|ch| {
                face.face()
                    .glyph_index(ch)
                    .expect("the face carries the letter")
            })
            .collect();
        let shaped = shape(&face, text, ShapeOptions::default());
        assert_ne!(
            shaped[3].glyph, isolated[0],
            "the first letter takes its initial form, not the isolated one"
        );
        let unkerned = shape(&face, "AV", ShapeOptions::default());
        let kerned = shape(
            &face,
            "AV",
            ShapeOptions {
                kern: true,
                ..ShapeOptions::default()
            },
        );
        let advance_a = i32::from(
            face.face()
                .glyph_hor_advance(isolated_glyph(&face, 'A'))
                .expect("A has an advance"),
        );
        assert_eq!(
            (unkerned[0].x_advance, unkerned[1].x_offset),
            (advance_a, 0),
            "kerning off: `A` steps its hmtx advance and `V` is not moved"
        );
        // Where `V` is drawn: after `A`'s advance, shifted by its own
        // offset. The table's pair closes that by 200 units.
        let drawn_v = |glyphs: &[ShapedGlyph]| glyphs[0].x_advance + glyphs[1].x_offset;
        assert_eq!(
            drawn_v(&unkerned) - drawn_v(&kerned),
            200,
            "kerning on: the pair closes by the table's value"
        );
    }

    fn isolated_glyph(face: &FontFace, ch: char) -> GlyphId {
        face.face()
            .glyph_index(ch)
            .expect("the face carries the character")
    }

    /// An Arabic segment shapes right to left: its glyphs come back in
    /// visual order, the last letter of the text first.
    #[test]
    fn an_arabic_segment_shapes_right_to_left() {
        assert_eq!(
            direction_of("\u{0639}\u{0631}\u{0628}\u{064A}"),
            Direction::RightToLeft
        );
        assert_eq!(direction_of("Readable"), Direction::LeftToRight);
        assert_eq!(
            direction_of("\u{05E2}\u{05D1}\u{05E8}"),
            Direction::RightToLeft
        );
    }

    /// The glyphs `rustybuzz::shape` answers for the buffer and features
    /// [`shape_with_context`] makes, through a shaper made for the call:
    /// what every shaping was before the face kept its shaper and plans.
    fn shaped_afresh(
        face: &FontFace,
        text: &str,
        range: std::ops::Range<usize>,
        options: ShapeOptions,
    ) -> Vec<ShapedGlyph> {
        shaped_by(face, text, range, options, |features, buffer| {
            rustybuzz::shape(&rustybuzz::Face::from_face(face.face()), features, buffer)
        })
    }

    /// A face's kept shaper and plans shape exactly what a shaper made
    /// afresh shapes, for every string asked of it in turn: Latin with and
    /// without kerning at two lengths (a plan kept for one length's ranges
    /// must not shape the other), Greek, Cyrillic, Arabic right to left on
    /// a legacy `kern` face, pieces shaped inside their context, upright
    /// columns, and the missing-glyph step. CJK equality: Korean, Japanese,
    /// Simplified and Traditional Chinese each, lying and standing.
    #[test]
    fn a_kept_shaper_shapes_what_a_fresh_one_shapes() {
        let options = [
            ShapeOptions::default(),
            ShapeOptions {
                kern: true,
                ..ShapeOptions::default()
            },
            ShapeOptions::upright(),
            ShapeOptions {
                missing_glyph: MissingGlyphAdvance::Constant,
                ..ShapeOptions::default()
            },
        ];
        let latin = [
            "AVAV",
            "AVAVAVAV",
            "To AV",
            "office affine",
            "\u{03B1}\u{03B2}\u{03B3} \u{0436}\u{0437}",
        ];
        let arabic = [
            "\u{0639}\u{0631}\u{0628}\u{064A} AV",
            "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
        ];
        let cjk = [
            "\u{D55C}\u{AD6D}\u{C5B4} \u{300C}\u{D14C}\u{C2A4}\u{D2B8}\u{300D}",
            "\u{3072}\u{3089}\u{304C}\u{306A}\u{30AB}\u{30BF}\u{30AB}\u{30CA}",
            "\u{7B80}\u{4F53}\u{4E2D}\u{6587}\u{3002}",
            "\u{7E41}\u{9AD4}\u{4E2D}\u{6587}\u{3002}",
        ];
        let faces = [
            (load_dejavu(), &latin[..]),
            (load_arabic_kern(), &arabic[..]),
            (load_noto_cjk(), &cjk[..]),
        ];
        for (face, texts) in &faces {
            // Twice over, so the second round shapes through plans the
            // first round made.
            for round in 0..2 {
                for text in *texts {
                    let middle = text.char_indices().nth(1).map_or(0, |(at, _)| at)
                        ..text.char_indices().nth(3).map_or(text.len(), |(at, _)| at);
                    for range in [0..text.len(), middle] {
                        for option in options {
                            assert_eq!(
                                shape_with_context(face, text, range.clone(), option),
                                shaped_afresh(face, text, range.clone(), option),
                                "round {round}: {text:?} {range:?} {option:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
