// Mixed-case proper nouns (Calibri / Hiragino / Noto) make doc-link
// linting noisy without code-clarity benefit.
#![allow(clippy::doc_markdown)]

//! PANOSE + OS/2 metric vectors for "best visual match" font fallback.
//!
//! When a PPTX deck declares e.g. `Yu Gothic Light` and the host has
//! no Yu Gothic install, the most faithful substitute is the locally
//! installed face whose glyph proportions and stroke characteristics
//! are closest. This module ships:
//!
//! 1. A static metric DB ([`known_metric_fonts`]) covering the Microsoft /
//!    Apple / Adobe / Google standard typefaces a PPTX deck is likely to
//!    declare. Each entry carries the canonical PANOSE-1 classification plus
//!    normalised OS/2 metric ratios (x-height, cap-height, ascent, descent,
//!    average advance - all expressed as a fraction of the em square).
//! 2. A [`FontMetricVector`] type plus [`metric_distance`] that computes a
//!    weighted distance between two vectors. Smaller distance = visually closer.
//! 3. Helpers to extract a metric vector from any TTF/OTF buffer via
//!    `ttf-parser`, and to find the best-match face from a candidate list (the
//!    static DB).

mod lookup;
mod resolver;

pub use lookup::*;
pub use resolver::*;

/// PANOSE-1 classification (10 byte values). Index meaning is
/// PANOSE-aware:
///
/// - `[0]` Family kind (Latin Text = 2, Latin Hand-written = 3, …).
/// - `[1]` Serif type / tool kind.
/// - `[2]` Weight (1–11, larger = heavier).
/// - `[3]` Proportion.
/// - `[4]` Contrast.
/// - `[5]` Stroke variation.
/// - `[6]` Arm style.
/// - `[7]` Letterform.
/// - `[8]` Midline.
/// - `[9]` x-Height.
///
/// `0` in any digit means "Any" (skip in distance computation).
pub type Panose = [u8; 10];

/// Normalised metric vector - every dimension expressed as a fraction
/// of the em square so cross-font comparison is unit-free.
///
/// Construct via [`FontMetricVector::from_face`] (any TTF/OTF buffer)
/// or look one up by family name in [`metric_for_family`].
#[derive(Debug, Clone, Copy)]
pub struct FontMetricVector {
    /// Optional PANOSE classification. `None` when the font has no
    /// `panose10` table or every byte is zero.
    pub panose: Option<Panose>,
    /// OS/2 weight class (100–900). Defaults to 400 when absent.
    pub weight: u16,
    /// Italic angle in degrees (positive = forward slant). 0 for
    /// upright faces.
    pub italic_angle: f32,
    /// Ratio of the OS/2 typo-ascender to the em square.
    /// Effective ascender / em - `hhea.Ascender` when OS/2 `fsSelection`
    /// USE_TYPO_METRICS (bit 7) is clear; `sTypoAscender` when set.
    /// `ttf_parser::Face::ascender()` already applies this selection per
    /// the OpenType spec, so values extracted via `from_face` are already
    /// "effective" regardless of which metric the font author chose.
    pub effective_ascender_ratio: f32,
    /// Effective descender / em (absolute value).
    pub effective_descender_ratio: f32,
    /// Ratio of the OS/2 sxHeight to the em square. `0.0` when the
    /// font omits sxHeight.
    pub x_height_ratio: f32,
    /// Ratio of the OS/2 sCapHeight to the em square. `0.0` when the
    /// font omits sCapHeight.
    pub cap_height_ratio: f32,
    /// Average ASCII glyph advance / em (rough proxy for glyph width).
    /// `0.0` when no advances were probed.
    pub avg_advance_ratio: f32,
}

impl FontMetricVector {
    /// Extract a metric vector from a parsed TTF/OTF face.
    ///
    /// Returns `None` when the face's `units_per_em` is zero - that's
    /// rare in production fonts but plausible for stripped subset fonts.
    ///
    /// PANOSE classification is not exposed by `ttf-parser` and is
    /// always `None` here; the static catalogue carries PANOSE
    /// values for every well-known typeface, and the distance helper
    /// silently skips PANOSE comparison when one side has no data.
    #[must_use]
    pub fn from_face(face: &ttf_parser::Face<'_>) -> Option<Self> {
        let upem = f32::from(face.units_per_em());
        if upem == 0.0 {
            return None;
        }
        let weight = face.weight().to_number();
        let italic_angle = face.italic_angle();
        let ascender_ratio = f32::from(face.ascender()) / upem;
        let descender_ratio = f32::from(face.descender()).abs() / upem;
        // Heights are measured from the outlines, falling back to OS/2: some
        // faces state heights their glyphs do not have (MS Gothic states an
        // x height of 0.449 em and draws 0.543).
        let x_height = outline_top(face, 'x').or_else(|| face.x_height());
        let cap_height = outline_top(face, 'H').or_else(|| face.capital_height());
        let x_height_ratio = x_height.map_or(0.0, |v| f32::from(v) / upem);
        let cap_height_ratio = cap_height.map_or(0.0, |v| f32::from(v) / upem);
        let avg_advance_ratio = avg_ascii_advance(face) / upem;
        Some(Self {
            panose: None,
            weight,
            italic_angle,
            effective_ascender_ratio: ascender_ratio,
            effective_descender_ratio: descender_ratio,
            x_height_ratio,
            cap_height_ratio,
            avg_advance_ratio,
        })
    }
}

/// Top of `c`'s outline in font units, or `None` when the face does not
/// map it or draws nothing for it.
fn outline_top(face: &ttf_parser::Face<'_>, c: char) -> Option<i16> {
    face.glyph_index(c)
        .and_then(|gid| face.glyph_bounding_box(gid))
        .map(|rect| rect.y_max)
}

fn avg_ascii_advance(face: &ttf_parser::Face<'_>) -> f32 {
    // Sample a-z + 0-9 + space - a reasonable proxy for "is this a
    // narrow vs wide font?" without iterating every codepoint.
    const SAMPLE: &[char] = &[
        ' ', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f', 'g',
        'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y',
        'z',
    ];
    let mut sum = 0_u32;
    let mut count = 0_u32;
    for ch in SAMPLE {
        if let Some(gid) = face.glyph_index(*ch)
            && let Some(adv) = face.glyph_hor_advance(gid)
        {
            sum += u32::from(adv);
            count += 1;
        }
    }
    sum.checked_div(count)
        .map_or(0.0, |avg| f32::from(u16::try_from(avg).unwrap_or(0)))
}

/// Weighted distance between two metric vectors. Smaller = visually
/// closer. Returns a non-negative `f32` with no upper bound; raw
/// values are typically in the 0..3 range when the comparand fonts
/// share a family kind.
///
/// Weights are tuned for "PANOSE family + serif type carries the most
/// signal, then proportions, then weight, then italic angle":
///
/// | Component | Weight |
/// |-----------|--------|
/// | PANOSE family kind (digit 0) mismatch | 4.0 |
/// | PANOSE serif type (digit 1) mismatch | 2.0 |
/// | PANOSE weight (digit 2) per-step | 0.5 |
/// | PANOSE remaining digits (3..=9) per mismatch | 0.25 |
/// | OS/2 weight delta / 100 | 0.6 |
/// | x-height ratio delta | 4.0 |
/// | cap-height ratio delta | 3.0 |
/// | avg advance ratio delta | 4.0 |
/// | effective ascender ratio delta | 0.5 |
/// | effective descender ratio delta | 0.5 |
/// | italic angle delta / 30deg | 1.0 |
///
/// The ascender and descender are line metrics, not letter shapes: two
/// faces drawn alike can space their lines apart (Arial states 0.905 em
/// above the baseline, Helvetica 0.770, and their letters match), so they
/// weigh less than the heights and the advance the letters are drawn to.
#[must_use]
pub fn metric_distance(a: &FontMetricVector, b: &FontMetricVector) -> f32 {
    let mut score = 0.0_f32;
    if let (Some(pa), Some(pb)) = (a.panose, b.panose) {
        if pa[0] != 0 && pb[0] != 0 && pa[0] != pb[0] {
            score += 4.0;
        }
        if pa[1] != 0 && pb[1] != 0 && pa[1] != pb[1] {
            score += 2.0;
        }
        if pa[2] != 0 && pb[2] != 0 {
            let weight_steps = f32::from((i16::from(pa[2]) - i16::from(pb[2])).abs());
            score += 0.5 * weight_steps;
        }
        for i in 3..10 {
            if pa[i] != 0 && pb[i] != 0 && pa[i] != pb[i] {
                score += 0.25;
            }
        }
    }
    score += 0.6 * ((i32::from(a.weight) - i32::from(b.weight)).abs() as f32 / 100.0);
    score += 4.0 * (a.x_height_ratio - b.x_height_ratio).abs();
    score += 3.0 * (a.cap_height_ratio - b.cap_height_ratio).abs();
    score += 4.0 * (a.avg_advance_ratio - b.avg_advance_ratio).abs();
    score += 0.5 * (a.effective_ascender_ratio - b.effective_ascender_ratio).abs();
    score += 0.5 * (a.effective_descender_ratio - b.effective_descender_ratio).abs();
    score += ((a.italic_angle - b.italic_angle).abs()) / 30.0;
    score
}

/// The script a catalogue face is cut for, beside Latin.
///
/// Every face here sets Latin. What separates them is whether the face
/// was *also* cut for a CJK script, and that is not a detail of
/// coverage: a face drawn so its Latin sits beside Hangul, kana or Han
/// is not a substitute for a Latin text face however close its
/// proportions are, and the proportions are all [`metric_distance`] can
/// see. `Apple SD Gothic Neo` measures nearer to `Inter Display` than
/// any Latin face in this catalogue does.
///
/// **A face carries the script it was cut for, not the scripts it can
/// render.** `Apple SD Gothic Neo` renders Latin perfectly well, so a
/// rule that kept every candidate whose coverage overlapped the
/// request's would keep it in a Latin face's pool and change nothing.
/// What disqualifies it is that its Latin was drawn to sit beside
/// Hangul.
///
/// The four CJK scripts are named and treated alike, as this project
/// requires everywhere it dispatches on a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceScript {
    /// Latin alone.
    Latin,
    /// Japanese: kana and Han as Japan cuts them.
    Jpan,
    /// Korean: Hangul.
    Hang,
    /// Chinese, simplified.
    Hans,
    /// Chinese, traditional.
    Hant,
}

/// The shape of a catalogue face's letters.
///
/// The second thing [`metric_distance`] cannot see. Serif-ness lives in
/// PANOSE byte 1 and a fixed advance in byte 3, and most rows here have
/// no PANOSE at all, so the terms that would read them are never added
/// and proportion alone decides. Proportion cannot tell a serif from a
/// sans: `Corbel` and `Candara` measure nearer to `EB Garamond` than to
/// any sans in this catalogue, and `Verdana` measures nearer to
/// `Roboto Mono`.
///
/// A dimension the data does not carry has to be carried by the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letterform {
    /// No serifs.
    Sans,
    /// Serifs: a Latin text serif, a Mincho, a Myeongjo, a Song or a Ming.
    Serif,
    /// Every glyph one advance wide.
    Mono,
    /// A hand's letters: joined, sloped, or drawn rather than set.
    Script,
}

/// Lookup table entry: family name → the script it is cut for, the
/// shape of its letters, and its canonical metric vector.
///
/// PANOSE values are taken from each vendor's official typography
/// documentation (Microsoft Typography, Apple developer docs, Adobe
/// Source Han, Google Noto). Ratios are extracted from the upstream
/// font binaries and rounded to 4 decimal places.
///
/// A row states the one script the face is cut for. A pan-CJK face that
/// draws more than one - `WenQuanYi Micro Hei` sets both Chinese
/// scripts - is filed under the one it is asked for, which costs it a
/// place among the other script's candidates and never puts it among a
/// Latin face's.
struct StaticMetric {
    family: &'static str,
    script: FaceScript,
    form: Letterform,
    vector: FontMetricVector,
}

/// Convenience constant for "no PANOSE data" entries.
const NO_PANOSE: Option<Panose> = None;

#[allow(clippy::too_many_arguments)]
const fn vec_(
    panose: Option<Panose>,
    weight: u16,
    italic_angle: f32,
    asc: f32,
    desc: f32,
    x: f32,
    cap: f32,
    adv: f32,
) -> FontMetricVector {
    FontMetricVector {
        panose,
        weight,
        italic_angle,
        effective_ascender_ratio: asc,
        effective_descender_ratio: desc,
        x_height_ratio: x,
        cap_height_ratio: cap,
        avg_advance_ratio: adv,
    }
}

mod apple_noto_cjk;
mod google_fonts;
mod microsoft_cjk;
mod microsoft_latin;
mod oss_latin;

#[cfg(test)]
mod tests;
