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

/// Static catalogue of well-known typefaces the resolver consults
/// before reaching for the optional system font scan.
///
/// Each row has been hand-curated against the upstream font's OS/2
/// table. When you add a new entry: extract the metric ratios with
/// `ttf-parser` from the official binary and add the family name in
/// the spelling PowerPoint uses (Latin name, no locale fullwidth).
#[allow(clippy::approx_constant)]
const KNOWN_METRIC_FONTS: &[StaticMetric] = &[
    // ── Microsoft ClearType collection (Windows preinstalled) ──
    StaticMetric {
        family: "Calibri",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 15, 5, 2, 2, 2, 4, 3, 2, 4]),
            400,
            0.0,
            0.952,
            0.269,
            0.467,
            0.632,
            0.463,
        ),
    },
    StaticMetric {
        family: "Calibri Light",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 15, 3, 2, 2, 2, 4, 3, 2, 4]),
            300,
            0.0,
            0.952,
            0.269,
            0.464,
            0.632,
            0.458,
        ),
    },
    StaticMetric {
        family: "Cambria",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 3, 5, 4, 6, 3, 2, 4]),
            400,
            0.0,
            0.95,
            0.222,
            0.467,
            0.667,
            0.498,
        ),
    },
    StaticMetric {
        family: "Constantia",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 3, 6, 2, 5, 3, 6, 3, 3, 3]),
            400,
            0.0,
            0.751,
            0.249,
            0.453,
            0.684,
            0.484,
        ),
    },
    StaticMetric {
        family: "Corbel",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 3, 2, 2, 4, 2, 2, 4]),
            400,
            0.0,
            0.744,
            0.256,
            0.464,
            0.653,
            0.467,
        ),
    },
    StaticMetric {
        family: "Consolas",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        // PANOSE read from `Consola.ttf` Version 5.32i through
        // fontTools. Byte 0 is 2, Latin Text.
        vector: vec_(
            Some([2, 11, 6, 9, 2, 2, 4, 3, 2, 4]),
            400,
            0.0,
            0.743,
            0.255,
            0.49,
            0.638,
            0.55,
        ),
    },
    StaticMetric {
        family: "Candara",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 14, 5, 2, 3, 3, 3, 4, 2, 4]),
            400,
            0.0,
            0.725,
            0.275,
            0.464,
            0.636,
            0.479,
        ),
    },
    // ── Microsoft legacy core ──
    StaticMetric {
        family: "Arial",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 4, 2, 2, 2, 2, 2, 4]),
            400,
            0.0,
            0.905,
            0.212,
            0.519,
            0.716,
            0.501,
        ),
    },
    StaticMetric {
        family: "Helvetica",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 4, 2, 2, 2, 2, 2, 4]),
            400,
            0.0,
            0.77,
            0.23,
            0.519,
            0.716,
            0.501,
        ),
    },
    StaticMetric {
        family: "Times New Roman",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 3, 5, 4, 5, 2, 3, 4]),
            400,
            0.0,
            0.891,
            0.216,
            0.448,
            0.662,
            0.464,
        ),
    },
    StaticMetric {
        family: "Times",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 3, 5, 4, 5, 2, 3, 4]),
            400,
            0.0,
            0.75,
            0.25,
            0.448,
            0.662,
            0.464,
        ),
    },
    StaticMetric {
        family: "Courier New",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(
            Some([2, 7, 4, 9, 2, 2, 4, 2, 2, 4]),
            400,
            0.0,
            0.832,
            0.3,
            0.421,
            0.571,
            0.6,
        ),
    },
    StaticMetric {
        family: "Verdana",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 4, 3, 5, 4, 4, 2, 4]),
            400,
            0.0,
            1.005,
            0.21,
            0.546,
            0.732,
            0.576,
        ),
    },
    StaticMetric {
        family: "Tahoma",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 4, 3, 5, 4, 4, 2, 4]),
            400,
            0.0,
            1.0,
            0.207,
            0.546,
            0.73,
            0.499,
        ),
    },
    StaticMetric {
        family: "Trebuchet MS",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 3, 2, 2, 2, 3, 2, 4]),
            400,
            0.0,
            0.939,
            0.222,
            0.522,
            0.717,
            0.501,
        ),
    },
    StaticMetric {
        family: "Georgia",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 2, 5, 4, 5, 2, 3, 3]),
            400,
            0.0,
            0.917,
            0.219,
            0.481,
            0.692,
            0.505,
        ),
    },
    StaticMetric {
        family: "Comic Sans MS",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(
            Some([3, 15, 7, 2, 3, 3, 2, 2, 2, 4]),
            400,
            0.0,
            1.102,
            0.291,
            0.54,
            0.759,
            0.53,
        ),
    },
    StaticMetric {
        family: "Impact",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 8, 6, 3, 9, 2, 5, 2, 4]),
            900,
            0.0,
            1.009,
            0.211,
            0.648,
            0.79,
            0.46,
        ),
    },
    // ── Microsoft Yu Gothic family (Japanese, JP locale Windows) ──
    StaticMetric {
        family: "Yu Gothic",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 4, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.222,
            0.522,
            0.751,
            0.517,
        ),
    },
    StaticMetric {
        family: "Yu Gothic UI",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 4, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.079,
            0.251,
            0.5,
            0.7,
            0.5,
        ),
    },
    StaticMetric {
        family: "Yu Gothic Medium",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            500,
            0.0,
            0.88,
            0.222,
            0.529,
            0.755,
            0.516,
        ),
    },
    StaticMetric {
        family: "Yu Gothic Light",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 3, 0, 0, 0, 0, 0, 0, 0]),
            300,
            0.0,
            0.88,
            0.222,
            0.519,
            0.754,
            0.485,
        ),
    },
    StaticMetric {
        family: "Yu Gothic Bold",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 8, 0, 0, 0, 0, 0, 0, 0]),
            700,
            0.0,
            0.88,
            0.222,
            0.547,
            0.774,
            0.545,
        ),
    },
    StaticMetric {
        family: "Yu Mincho",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.222,
            0.47,
            0.742,
            0.498,
        ),
    },
    StaticMetric {
        family: "Meiryo",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.06,
            0.44,
            0.552,
            0.736,
            0.559,
        ),
    },
    StaticMetric {
        family: "Meiryo UI",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.06,
            0.21,
            0.552,
            0.736,
            0.559,
        ),
    },
    StaticMetric {
        family: "MS Gothic",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.543,
            0.77,
            0.5,
        ),
    },
    StaticMetric {
        family: "MS PGothic",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.449,
            0.68,
            0.461,
        ),
    },
    StaticMetric {
        family: "MS UI Gothic",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.449,
            0.68,
            0.461,
        ),
    },
    StaticMetric {
        family: "MS Mincho",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.453,
            0.684,
            0.5,
        ),
    },
    StaticMetric {
        family: "MS PMincho",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.449,
            0.68,
            0.457,
        ),
    },
    // ── Microsoft Korean ──
    StaticMetric {
        family: "Malgun Gothic",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.088,
            0.242,
            0.513,
            0.719,
            0.512,
        ),
    },
    StaticMetric {
        family: "Batang",
        script: FaceScript::Hang,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.858,
            0.142,
            0.478,
            0.715,
            0.545,
        ),
    },
    StaticMetric {
        family: "Gulim",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.858,
            0.142,
            0.539,
            0.734,
            0.525,
        ),
    },
    StaticMetric {
        family: "Dotum",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.858,
            0.142,
            0.519,
            0.715,
            0.523,
        ),
    },
    // ── Microsoft Chinese (Simplified) ──
    StaticMetric {
        family: "Microsoft YaHei",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.058,
            0.262,
            0.54,
            0.756,
            0.544,
        ),
    },
    StaticMetric {
        family: "Microsoft YaHei UI",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.016,
            0.25,
            0.54,
            0.756,
            0.544,
        ),
    },
    StaticMetric {
        family: "SimSun",
        script: FaceScript::Hans,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 1, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.453,
            0.684,
            0.5,
        ),
    },
    StaticMetric {
        family: "SimHei",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.859,
            0.141,
            0.457,
            0.688,
            0.5,
        ),
    },
    // ── Microsoft Chinese (Traditional) ──
    StaticMetric {
        family: "Microsoft JhengHei",
        script: FaceScript::Hant,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.076,
            0.25,
            0.54,
            0.756,
            0.535,
        ),
    },
    StaticMetric {
        family: "Microsoft JhengHei UI",
        script: FaceScript::Hant,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.058,
            0.250,
            0.520,
            0.720,
            0.485,
        ),
    },
    StaticMetric {
        family: "PMingLiU",
        script: FaceScript::Hant,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 1, 6, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.801,
            0.199,
            0.43,
            0.659,
            0.437,
        ),
    },
    StaticMetric {
        family: "MingLiU",
        script: FaceScript::Hant,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 1, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.801,
            0.199,
            0.43,
            0.659,
            0.5,
        ),
    },
    // ── Apple system (macOS preinstalled) ──
    StaticMetric {
        family: "Hiragino Sans",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.12,
            0.55,
            0.771,
            0.593,
        ),
    },
    StaticMetric {
        family: "Hiragino Kaku Gothic ProN",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.12,
            0.545,
            0.766,
            0.574,
        ),
    },
    StaticMetric {
        family: "Hiragino Kaku Gothic Pro",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.12,
            0.545,
            0.766,
            0.574,
        ),
    },
    StaticMetric {
        family: "Hiragino Mincho ProN",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.12,
            0.538,
            0.758,
            0.539,
        ),
    },
    StaticMetric {
        family: "Hiragino Mincho Pro",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.88,
            0.12,
            0.538,
            0.758,
            0.539,
        ),
    },
    StaticMetric {
        family: "Apple SD Gothic Neo",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.9,
            0.3,
            0.538,
            0.713,
            0.481,
        ),
    },
    StaticMetric {
        family: "PingFang SC",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.06,
            0.34,
            0.52,
            0.714,
            0.524,
        ),
    },
    StaticMetric {
        family: "PingFang TC",
        script: FaceScript::Hant,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.06,
            0.34,
            0.52,
            0.714,
            0.524,
        ),
    },
    StaticMetric {
        family: "Songti SC",
        script: FaceScript::Hans,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 1, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.06,
            0.34,
            0.444,
            0.688,
            0.453,
        ),
    },
    StaticMetric {
        family: "Songti TC",
        script: FaceScript::Hant,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 1, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.06,
            0.34,
            0.444,
            0.688,
            0.453,
        ),
    },
    // ── Adobe Source Han (pan-CJK Adobe) ──
    StaticMetric {
        family: "Source Han Sans JP",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.500,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Serif JP",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.490,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Sans KR",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.500,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Serif KR",
        script: FaceScript::Hang,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.490,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Sans SC",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.520,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Serif SC",
        script: FaceScript::Hans,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.490,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Sans TC",
        script: FaceScript::Hant,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.520,
            0.733,
            0.500,
        ),
    },
    StaticMetric {
        family: "Source Han Serif TC",
        script: FaceScript::Hant,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.160,
            0.288,
            0.490,
            0.733,
            0.500,
        ),
    },
    // ── Google Noto (pan-CJK + Latin) ──
    StaticMetric {
        family: "Noto Sans JP",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.16,
            0.288,
            0.543,
            0.733,
            0.528,
        ),
    },
    StaticMetric {
        family: "Noto Serif JP",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.151,
            0.288,
            0.516,
            0.733,
            0.548,
        ),
    },
    StaticMetric {
        family: "Noto Sans KR",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.16,
            0.288,
            0.543,
            0.733,
            0.528,
        ),
    },
    StaticMetric {
        family: "Noto Serif KR",
        script: FaceScript::Hang,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.151,
            0.288,
            0.516,
            0.733,
            0.548,
        ),
    },
    StaticMetric {
        family: "Noto Sans SC",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.16,
            0.288,
            0.543,
            0.733,
            0.528,
        ),
    },
    StaticMetric {
        family: "Noto Serif SC",
        script: FaceScript::Hans,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.151,
            0.288,
            0.516,
            0.733,
            0.548,
        ),
    },
    StaticMetric {
        family: "Noto Sans TC",
        script: FaceScript::Hant,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.16,
            0.288,
            0.543,
            0.733,
            0.528,
        ),
    },
    StaticMetric {
        family: "Noto Serif TC",
        script: FaceScript::Hant,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            1.151,
            0.288,
            0.516,
            0.733,
            0.548,
        ),
    },
    // ── Liberation / OSS metric clones (Latin, ship with most distros) ──
    StaticMetric {
        family: "Carlito",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 15, 5, 2, 2, 2, 4, 3, 2, 4]),
            400,
            0.0,
            0.952,
            0.269,
            0.478,
            0.642,
            0.463,
        ),
    },
    StaticMetric {
        family: "Arimo",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 4, 2, 2, 2, 2, 2, 4]),
            400,
            0.0,
            0.905,
            0.212,
            0.528,
            0.688,
            0.501,
        ),
    },
    StaticMetric {
        family: "Tinos",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 3, 5, 4, 5, 2, 3, 4]),
            400,
            0.0,
            0.891,
            0.216,
            0.459,
            0.655,
            0.464,
        ),
    },
    StaticMetric {
        family: "Cousine",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(
            Some([2, 7, 4, 9, 2, 2, 4, 2, 2, 4]),
            400,
            0.0,
            0.832,
            0.3,
            0.528,
            0.659,
            0.6,
        ),
    },
    StaticMetric {
        family: "Caladea",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 3, 5, 4, 6, 3, 2, 4]),
            400,
            0.0,
            0.9,
            0.25,
            0.467,
            0.667,
            0.46,
        ),
    },
    StaticMetric {
        family: "Liberation Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 4, 2, 2, 2, 2, 2, 4]),
            400,
            0.0,
            0.905,
            0.212,
            0.528,
            0.688,
            0.501,
        ),
    },
    StaticMetric {
        family: "Liberation Serif",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 2, 6, 3, 5, 4, 5, 2, 3, 4]),
            400,
            0.0,
            0.891,
            0.216,
            0.459,
            0.655,
            0.464,
        ),
    },
    StaticMetric {
        family: "Liberation Mono",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(
            Some([2, 7, 4, 9, 2, 2, 4, 2, 2, 4]),
            400,
            0.0,
            0.832,
            0.3,
            0.528,
            0.659,
            0.6,
        ),
    },
    StaticMetric {
        family: "DejaVu Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 3, 8, 4, 2, 2, 2, 4]),
            400,
            0.0,
            0.928,
            0.236,
            0.547,
            0.728,
            0.58,
        ),
    },
    StaticMetric {
        family: "DejaVu Serif",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 6, 6, 3, 5, 4, 5, 2, 4, 4]),
            400,
            0.0,
            0.928,
            0.236,
            0.519,
            0.73,
            0.581,
        ),
    },
    StaticMetric {
        family: "DejaVu Sans Mono",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(
            Some([2, 11, 6, 9, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.928,
            0.236,
            0.547,
            0.729,
            0.6,
        ),
    },
    // ── Google Fonts popular Latin web faces ──
    StaticMetric {
        family: "Lato",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 2, 2, 2, 2, 3, 2, 4]),
            400,
            0.0,
            0.985,
            0.215,
            0.51,
            0.716,
            0.51,
        ),
    },
    StaticMetric {
        family: "Raleway",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 2, 2, 2, 2, 2, 4]),
            400,
            0.0,
            0.94,
            0.234,
            0.521,
            0.715,
            0.525,
        ),
    },
    StaticMetric {
        family: "Roboto",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            400,
            0.0,
            0.927,
            0.244,
            0.528,
            0.711,
            0.509,
        ),
    },
    StaticMetric {
        family: "Open Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 6, 6, 3, 5, 4, 2, 2, 4]),
            400,
            0.0,
            1.069,
            0.293,
            0.535,
            0.713,
            0.528,
        ),
    },
    // Read from `Inter-Regular.ttf` of the official Inter 4.1 release
    // (rsms/inter) through `FontMetricVector::from_face`.
    StaticMetric {
        family: "Inter",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.969, 0.241, 0.546, 0.728, 0.544),
    },
    // Inter's display optical size, read from `InterDisplay-Regular.ttf`
    // of the official Inter 4.1 release (rsms/inter) through
    // `FontMetricVector::from_face`. It shares Inter's cap height
    // (1490/2048) and differs in the x-height (1056 against 1118) and
    // the average advance, which is what an optical size for display
    // setting changes. A deck that names it is asking for a bar
    // measured against this face rather than against Inter.
    StaticMetric {
        family: "Inter Display",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.969, 0.241, 0.516, 0.728, 0.502),
    },
    StaticMetric {
        family: "Source Sans Pro",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 3, 4, 2, 2, 2, 4]),
            400,
            0.0,
            0.984,
            0.273,
            0.486,
            0.660,
            0.495,
        ),
    },
    StaticMetric {
        family: "Source Serif Pro",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 3, 5, 4, 5, 2, 2, 4]),
            400,
            0.0,
            0.984,
            0.273,
            0.475,
            0.660,
            0.510,
        ),
    },
    StaticMetric {
        family: "Montserrat",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.968, 0.251, 0.525, 0.7, 0.567),
    },
    StaticMetric {
        family: "Pretendard",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.952, 0.241, 0.53, 0.707, 0.52),
    },
    StaticMetric {
        family: "Pretendard Variable",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.952, 0.241, 0.53, 0.707, 0.52),
    },
    StaticMetric {
        family: "NanumGothic",
        script: FaceScript::Hang,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.856, 0.144, 0.542, 0.743, 0.536),
    },
    StaticMetric {
        family: "NanumMyeongjo",
        script: FaceScript::Hang,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.92, 0.231, 0.47, 0.737, 0.5),
    },
    StaticMetric {
        family: "IPAGothic",
        script: FaceScript::Jpan,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.880, 0.120, 0.500, 0.720, 0.500),
    },
    StaticMetric {
        family: "IPAMincho",
        script: FaceScript::Jpan,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.880, 0.120, 0.490, 0.720, 0.500),
    },
    StaticMetric {
        family: "WenQuanYi Micro Hei",
        script: FaceScript::Hans,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.880, 0.120, 0.500, 0.720, 0.500),
    },
    // ── Google Fonts: condensed / display ──
    //
    // PPTX decks frequently embed these tall narrow display faces (Google
    // Slides templates love them). Without metric entries the renderer
    // falls back to Helvetica / Arial - `avg_advance_ratio ≈ 0.55` - // which is ~25% wider than the authored font, blowing through wrap
    // boundaries and turning single-line headings into two-line wraps.
    // Metrics are read from each font's OS/2 + hhea tables on
    // upstream Google Fonts binaries (UnitsPerEm-normalized).
    StaticMetric {
        family: "Anton",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 9, 5, 2, 2, 2, 2, 4, 4]),
            400,
            0.0,
            1.176,
            0.329,
            0.733,
            0.859,
            0.455,
        ),
    },
    StaticMetric {
        family: "Bebas Neue",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.9, 0.3, 0.7, 0.7, 0.385),
    },
    StaticMetric {
        family: "Oswald",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 8, 6, 2, 2, 2, 4, 2, 4]),
            400,
            0.0,
            1.193,
            0.289,
            0.578,
            0.81,
            0.414,
        ),
    },
    StaticMetric {
        family: "Roboto Condensed",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 6, 2, 2, 2, 4, 2, 4]),
            400,
            0.0,
            0.927,
            0.244,
            0.528,
            0.711,
            0.449,
        ),
    },
    // ── Google Fonts: geometric / humanist sans (modern web body) ──
    StaticMetric {
        family: "Alata",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.1, 0.28, 0.459, 0.735, 0.53),
    },
    StaticMetric {
        family: "Poppins",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 4, 2, 2, 2, 2, 4]),
            400,
            0.0,
            1.05,
            0.35,
            0.548,
            0.7,
            0.56,
        ),
    },
    StaticMetric {
        family: "Nunito",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 3, 4, 6, 2, 2, 4]),
            400,
            0.0,
            1.01,
            0.353,
            0.493,
            0.712,
            0.525,
        ),
    },
    StaticMetric {
        family: "Nunito Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.011, 0.353, 0.486, 0.7, 0.525),
    },
    StaticMetric {
        family: "Work Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(
            Some([2, 11, 5, 3, 3, 4, 2, 2, 2, 4]),
            400,
            0.0,
            0.93,
            0.243,
            0.5,
            0.66,
            0.55,
        ),
    },
    StaticMetric {
        family: "Quicksand",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.0, 0.25, 0.516, 0.7, 0.516),
    },
    StaticMetric {
        family: "Mulish",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.005, 0.25, 0.502, 0.7, 0.536),
    },
    StaticMetric {
        family: "Karla",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.917, 0.252, 0.479, 0.628, 0.519),
    },
    StaticMetric {
        family: "DM Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.992, 0.31, 0.526, 0.7, 0.53),
    },
    StaticMetric {
        family: "Rubik",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.935, 0.25, 0.52, 0.7, 0.536),
    },
    StaticMetric {
        family: "Outfit",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.0, 0.26, 0.475, 0.694, 0.505),
    },
    StaticMetric {
        family: "Manrope",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.066, 0.3, 0.54, 0.72, 0.524),
    },
    // ── Google Fonts: serif (classical / editorial) ──
    StaticMetric {
        family: "Playfair Display",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 5, 6, 5, 5, 2, 2, 4]),
            400,
            0.0,
            1.082,
            0.25,
            0.515,
            0.708,
            0.493,
        ),
    },
    StaticMetric {
        family: "Merriweather",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(
            Some([2, 4, 5, 3, 5, 4, 6, 2, 2, 4]),
            400,
            0.0,
            0.98,
            0.27,
            0.555,
            0.743,
            0.56,
        ),
    },
    StaticMetric {
        family: "Lora",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.006, 0.274, 0.5, 0.7, 0.519),
    },
    StaticMetric {
        family: "PT Serif",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.039, 0.286, 0.5, 0.7, 0.503),
    },
    StaticMetric {
        family: "Crimson Text",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.949, 0.351, 0.424, 0.646, 0.443),
    },
    StaticMetric {
        family: "EB Garamond",
        script: FaceScript::Latin,
        form: Letterform::Serif,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.007, 0.298, 0.405, 0.653, 0.442),
    },
    // ── Google Fonts: monospace / dev ──
    StaticMetric {
        family: "Roboto Mono",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.048, 0.271, 0.528, 0.711, 0.601),
    },
    StaticMetric {
        family: "Source Code Pro",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.984, 0.273, 0.486, 0.66, 0.6),
    },
    StaticMetric {
        family: "Fira Code",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.99, 0.322, 0.526, 0.689, 0.6),
    },
    StaticMetric {
        family: "JetBrains Mono",
        script: FaceScript::Latin,
        form: Letterform::Mono,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.02, 0.3, 0.55, 0.73, 0.6),
    },
    // ── Google Fonts: PT family (pan-Cyrillic + Latin) ──
    StaticMetric {
        family: "PT Sans",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.018, 0.276, 0.5, 0.7, 0.492),
    },
    StaticMetric {
        family: "PT Sans Narrow",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.018, 0.276, 0.5, 0.7, 0.399),
    },
    // ── Google Fonts: brand / blackletter ──
    StaticMetric {
        family: "Bebas",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.950, 0.200, 0.500, 0.690, 0.430),
    },
    StaticMetric {
        family: "Archivo Black",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 900, 0.0, 0.878, 0.21, 0.528, 0.688, 0.62),
    },
    StaticMetric {
        family: "Archivo Narrow",
        script: FaceScript::Latin,
        form: Letterform::Sans,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.035, 0.312, 0.526, 0.686, 0.412),
    },
    // ── Google Fonts: handwriting / script ──
    StaticMetric {
        family: "Dancing Script",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.92, 0.28, 0.332, 0.72, 0.417),
    },
    StaticMetric {
        family: "Pacifico",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(NO_PANOSE, 400, 0.0, 1.303, 0.45, 0.47, 0.877, 0.469),
    },
    StaticMetric {
        family: "Caveat",
        script: FaceScript::Latin,
        form: Letterform::Script,
        vector: vec_(NO_PANOSE, 400, 0.0, 0.96, 0.3, 0.355, 0.7, 0.38),
    },
    // ── Google Fonts: special-purpose CJK gateways ──
    // (Anton/Alata-equivalents in CJK already covered by Source Han / Noto.)
];

/// Look up the canonical metric vector for `family` (case-insensitive
/// equality on the Latin spelling). Returns `None` when the family
/// isn't in the static catalogue.
#[must_use]
pub fn metric_for_family(family: &str) -> Option<FontMetricVector> {
    let needle = family.trim().to_ascii_lowercase();
    KNOWN_METRIC_FONTS
        .iter()
        .find(|s| s.family.eq_ignore_ascii_case(&needle))
        .map(|s| s.vector)
}

/// The script the catalogue says `family` is cut for, or `None` for a
/// family it does not hold.
#[must_use]
pub fn script_of_family(family: &str) -> Option<FaceScript> {
    row_of(family).map(|s| s.script)
}

/// The shape the catalogue says `family`'s letters take, or `None` for
/// a family it does not hold.
#[must_use]
pub fn letterform_of_family(family: &str) -> Option<Letterform> {
    row_of(family).map(|s| s.form)
}

/// The catalogue's row for `family`, matched on the Latin spelling
/// without regard to case.
fn row_of(family: &str) -> Option<&'static StaticMetric> {
    let needle = family.trim().to_ascii_lowercase();
    KNOWN_METRIC_FONTS
        .iter()
        .find(|s| s.family.eq_ignore_ascii_case(&needle))
}

/// Every catalogue face that could stand in for `family`: the ones cut
/// for the same script whose letters take the same shape, `family`
/// itself excluded.
///
/// This is the pool a visual substitute is chosen from, and the two
/// filters are the whole point of it. [`metric_distance`] compares
/// proportions, and proportions cannot tell a Latin text face from the
/// Latin in a face cut for Hangul, nor a serif from a sans. The pool
/// answers both questions before the distance is asked, so no weight
/// can put a wrong answer back.
///
/// A family the catalogue does not hold has no pool: nothing is known
/// about what it sets or how its letters are shaped, and a substitute
/// chosen for it would be chosen on proportions alone.
pub fn metric_siblings_of(
    family: &str,
) -> impl Iterator<Item = (&'static str, &'static FontMetricVector)> + '_ {
    let row = row_of(family);
    KNOWN_METRIC_FONTS
        .iter()
        .filter(move |s| row.is_some_and(|row| row.script == s.script && row.form == s.form))
        .filter(move |s| !s.family.eq_ignore_ascii_case(family.trim()))
        .map(|s| (s.family, &s.vector))
}

/// Iterate `(family_name, &FontMetricVector)` over every entry in the
/// static catalogue. Useful for `find_best_metric_match` candidate
/// pools and for test coverage.
pub fn known_metric_fonts() -> impl Iterator<Item = (&'static str, &'static FontMetricVector)> {
    KNOWN_METRIC_FONTS.iter().map(|s| (s.family, &s.vector))
}

/// Pick the entry from `candidates` whose metric vector is closest to
/// `target`. Returns `None` when `candidates` is empty.
///
/// The order of equally-good candidates depends on iteration order - /// callers should pre-sort if a deterministic tie-break is needed.
pub fn find_best_metric_match<'a, I>(target: &FontMetricVector, candidates: I) -> Option<&'a str>
where
    I: IntoIterator<Item = (&'a str, &'a FontMetricVector)>,
{
    let mut best: Option<(&'a str, f32)> = None;
    for (name, vector) in candidates {
        let dist = metric_distance(target, vector);
        match best {
            Some((_, current)) if dist >= current => {}
            _ => best = Some((name, dist)),
        }
    }
    best.map(|(name, _)| name)
}

/// Resolver over the static catalogue that picks the best visual substitute for a target
/// typeface. Construct via [`MetricResolver::new`].
#[derive(Default)]
pub struct MetricResolver {
    candidates: Vec<(String, FontMetricVector)>,
}

impl MetricResolver {
    /// Build a resolver backed by the static catalogue alone - every
    /// entry in [`known_metric_fonts`] becomes a candidate. Determinism
    /// preserved: same input → same best match on every machine.
    #[must_use]
    pub fn new() -> Self {
        let mut candidates: Vec<(String, FontMetricVector)> = known_metric_fonts()
            .map(|(name, vec)| (name.to_string(), *vec))
            .collect();
        // Sort so the iteration order in `find_best_metric_match` is
        // stable across builds (HashMap<&str, _>'s order would not be).
        candidates.sort_by(|(a, _), (b, _)| a.cmp(b));
        Self { candidates }
    }

    /// Return the family name whose metrics are closest to `target`.
    /// Returns `None` only when the resolver has no candidates (e.g.
    /// constructed from an empty list).
    #[must_use]
    pub fn best_match(&self, target: &FontMetricVector) -> Option<&str> {
        find_best_metric_match(target, self.candidates.iter().map(|(n, v)| (n.as_str(), v)))
    }

    /// Convenience: take a target *family name* (string), look it up
    /// in the catalogue to get its metric vector, then ask for the best
    /// substitute among the faces cut for the same script. Returns
    /// `None` when the family is not catalogued.
    ///
    /// A candidate the catalogue does not name - a face the host scan
    /// found - is kept. The catalogue can say a face is cut for another
    /// script; a scanned face says nothing, and this does not invent an
    /// answer for it.
    #[must_use]
    pub fn best_substitute_for(&self, family: &str) -> Option<&str> {
        let target = metric_for_family(family)?;
        let script = script_of_family(family);
        find_best_metric_match(
            &target,
            self.candidates
                .iter()
                .filter(|(name, _)| !name.eq_ignore_ascii_case(family.trim()))
                .filter(|(name, _)| match script_of_family(name) {
                    Some(candidate) => Some(candidate) == script,
                    None => true,
                })
                .map(|(n, v)| (n.as_str(), v)),
        )
    }
}

/// The family a host face is catalogued under: its first `name` record
/// with the family id that decodes, on either platform, so a face
/// named through Macintosh records alone is catalogued too.
#[must_use]
pub fn family_of(face: &ttf_parser::Face<'_>) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
        .find_map(|n| crate::name_table::name_record_text(&n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every catalogue row whose face was read into
    /// `data/catalogue-ratios.tsv` states the ratios
    /// [`FontMetricVector::from_face`] reads from that face's file: ascender
    /// and descender as `ttf-parser` reports them, heights from the
    /// outlines, and the mean advance of the same sample.
    #[test]
    fn catalogue_agrees_with_the_font_files() {
        const RATIOS: &str = include_str!("../data/catalogue-ratios.tsv");
        const TOLERANCE: f32 = 0.006;
        struct Row<'a> {
            family: &'a str,
            aliases: Vec<&'a str>,
            weight: u16,
            values: [f32; 5],
        }
        let rows: Vec<Row<'_>> = RATIOS
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                let n = |i: usize| f[i].parse::<f32>().expect("a ratio");
                Row {
                    family: f[0],
                    aliases: f[1].split('|').filter(|a| !a.is_empty()).collect(),
                    weight: f[2].parse().expect("a weight"),
                    values: [n(3), n(4), n(5), n(6), n(7)],
                }
            })
            .collect();
        let mut wrong = Vec::new();
        let mut checked = 0;
        for row in KNOWN_METRIC_FONTS {
            let v = row.vector;
            let by_alias: Vec<&Row<'_>> = rows
                .iter()
                .filter(|r| r.aliases.iter().any(|a| a.eq_ignore_ascii_case(row.family)))
                .collect();
            let candidates: Vec<&Row<'_>> = if by_alias.is_empty() {
                rows.iter()
                    .filter(|r| r.family.eq_ignore_ascii_case(row.family))
                    .collect()
            } else {
                by_alias
            };
            let Some(file) = candidates
                .into_iter()
                .min_by_key(|r| r.weight.abs_diff(v.weight))
            else {
                continue;
            };
            checked += 1;
            let catalogue = [
                v.effective_ascender_ratio,
                v.effective_descender_ratio,
                v.x_height_ratio,
                v.cap_height_ratio,
                v.avg_advance_ratio,
            ];
            let fields = ["ascender", "descender", "x height", "cap height", "advance"];
            for ((field, file), catalogue) in fields.iter().zip(file.values).zip(catalogue) {
                if (file - catalogue).abs() > TOLERANCE {
                    wrong.push(format!(
                        "{} {field}: catalogue {catalogue:.3}, file {file:.3}",
                        row.family
                    ));
                }
            }
        }
        assert!(
            checked >= 100,
            "only {checked} catalogue rows have a file to check against"
        );
        assert!(
            wrong.is_empty(),
            "{} values differ:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    fn vec_with(panose: Option<Panose>, asc: f32, x: f32, cap: f32, adv: f32) -> FontMetricVector {
        FontMetricVector {
            panose,
            weight: 400,
            italic_angle: 0.0,
            effective_ascender_ratio: asc,
            effective_descender_ratio: 0.25,
            x_height_ratio: x,
            cap_height_ratio: cap,
            avg_advance_ratio: adv,
        }
    }

    #[test]
    fn metric_for_family_known_yu_gothic() {
        let m = metric_for_family("Yu Gothic").expect("Yu Gothic in catalogue");
        assert_eq!(m.weight, 400);
        assert!(m.x_height_ratio > 0.0);
    }

    #[test]
    fn metric_for_family_case_insensitive() {
        let a = metric_for_family("calibri").expect("lowercase");
        let b = metric_for_family("Calibri").expect("titlecase");
        assert_eq!(a.weight, b.weight);
        assert_eq!(a.x_height_ratio, b.x_height_ratio);
    }

    #[test]
    fn metric_for_family_unknown_returns_none() {
        assert!(metric_for_family("DefinitelyNotAFont").is_none());
    }

    #[test]
    fn metric_distance_zero_for_identical_vectors() {
        let v = vec_with(Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]), 0.9, 0.5, 0.7, 0.5);
        assert!(metric_distance(&v, &v).abs() < 1e-6);
    }

    #[test]
    fn metric_distance_penalises_panose_family_mismatch() {
        let serif = vec_with(Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]), 0.9, 0.5, 0.7, 0.5);
        let symbol = vec_with(Some([5, 0, 0, 0, 0, 0, 0, 0, 0, 0]), 0.9, 0.5, 0.7, 0.5);
        assert!(metric_distance(&serif, &symbol) >= 4.0);
    }

    #[test]
    fn metric_distance_smaller_for_metric_clone() {
        // Calibri vs Carlito are metric clones - they should be much
        // closer than Calibri vs Times New Roman.
        let calibri = metric_for_family("Calibri").unwrap();
        let carlito = metric_for_family("Carlito").unwrap();
        let times = metric_for_family("Times New Roman").unwrap();
        let close = metric_distance(&calibri, &carlito);
        let far = metric_distance(&calibri, &times);
        assert!(close < far, "close={close}, far={far}");
        assert!(close < 0.1, "close={close} should be near-zero");
    }

    #[test]
    fn yu_gothic_closest_substitute_is_a_japanese_face() {
        let resolver = MetricResolver::new();
        let pick = resolver
            .best_substitute_for("Yu Gothic")
            .expect("substitute exists");
        let candidates = [
            "Yu Gothic",
            "Yu Gothic UI",
            "Yu Gothic Medium",
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Hiragino Kaku Gothic Pro",
            "Meiryo",
            "Meiryo UI",
            "MS Gothic",
            "MS PGothic",
            "MS UI Gothic",
            "Source Han Sans JP",
            "Noto Sans JP",
            "Apple SD Gothic Neo",
            "Malgun Gothic",
            "PingFang SC",
            "PingFang TC",
            "Microsoft YaHei",
            "Microsoft YaHei UI",
            "Microsoft JhengHei",
            "Microsoft JhengHei UI",
            "IPAGothic",
        ];
        assert!(
            candidates.contains(&pick),
            "Yu Gothic substitute resolved to {pick}, expected a CJK gothic face"
        );
    }

    #[test]
    fn calibri_closest_substitute_is_carlito_or_corbel() {
        let resolver = MetricResolver::new();
        let pick = resolver
            .best_substitute_for("Calibri")
            .expect("substitute exists");
        // Carlito is the dedicated metric clone; Corbel is the next-
        // closest Microsoft humanist sans. Either is a great pick.
        assert!(
            ["Calibri", "Calibri Light", "Carlito", "Corbel"].contains(&pick),
            "Calibri substitute resolved to {pick}"
        );
    }

    #[test]
    fn times_new_roman_substitute_is_a_serif() {
        let resolver = MetricResolver::new();
        let pick = resolver
            .best_substitute_for("Times New Roman")
            .expect("substitute exists");
        assert!(
            [
                "Times New Roman",
                "Times",
                "Tinos",
                "Liberation Serif",
                "Source Serif Pro"
            ]
            .contains(&pick),
            "Times substitute resolved to {pick}"
        );
    }

    /// The face `family` is nearest to among the ones it could stand in
    /// for.
    /// Faces drawn alike stand in for each other though their lines are
    /// spaced apart: the ascender and descender weigh less than the
    /// letters, so Arial's nearest is Helvetica, the face a Mac sets in
    /// its place, and Times New Roman's is its metric clone.
    #[test]
    fn a_face_drawn_alike_is_nearer_than_one_spaced_alike() {
        assert_eq!(nearest_sibling("Arial").as_deref(), Some("Helvetica"));
        assert_eq!(
            nearest_sibling("Times New Roman").as_deref(),
            Some("Liberation Serif")
        );
    }

    fn nearest_sibling(family: &str) -> Option<String> {
        let target = metric_for_family(family)?;
        let mut scored: Vec<(&'static str, f32)> = metric_siblings_of(family)
            .map(|(name, vector)| (name, metric_distance(&target, vector)))
            .collect();
        scored.sort_by(|a, b| {
            a.1.partial_cmp(&b.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(b.0))
        });
        scored.first().map(|(name, _)| (*name).to_owned())
    }

    /// A Latin sans stands in for a Latin sans.
    ///
    /// Ten faces rather than one, because a single one can be satisfied
    /// by moving a weight until it comes out right while the others stay
    /// wrong. Each of these measures nearest to something a deck asking
    /// for a Latin sans cannot be given: `Inter Display` to
    /// `Apple SD Gothic Neo`, `DejaVu Sans` and `Verdana` to
    /// `Roboto Mono`, `Corbel` and `Candara` to `EB Garamond`,
    /// `PT Sans Narrow` to a handwriting face.
    #[test]
    fn a_latin_sans_stands_in_for_a_latin_sans() {
        for family in [
            "Inter",
            "Inter Display",
            "DejaVu Sans",
            "Corbel",
            "Candara",
            "Verdana",
            "Montserrat",
            "Alata",
            "Source Sans Pro",
            "PT Sans Narrow",
        ] {
            let near = nearest_sibling(family).expect("a catalogued Latin sans has siblings");
            assert_eq!(
                script_of_family(&near),
                Some(FaceScript::Latin),
                "{family} would be set in {near}, which is cut for another script"
            );
            assert_eq!(
                letterform_of_family(&near),
                Some(Letterform::Sans),
                "{family} would be set in {near}"
            );
        }
    }

    /// The pool a substitute is chosen from holds one script and one
    /// letterform, so no weight can put a wrong answer into it.
    ///
    /// This looks at no distance at all, which is why nothing in
    /// [`metric_distance`] can be moved to make it pass.
    #[test]
    fn a_sibling_pool_holds_one_script_and_one_letterform() {
        for (family, script, form) in [
            ("Inter Display", FaceScript::Latin, Letterform::Sans),
            ("EB Garamond", FaceScript::Latin, Letterform::Serif),
            ("JetBrains Mono", FaceScript::Latin, Letterform::Mono),
            ("Caveat", FaceScript::Latin, Letterform::Script),
            ("Yu Gothic", FaceScript::Jpan, Letterform::Sans),
            ("Yu Mincho", FaceScript::Jpan, Letterform::Serif),
            ("Malgun Gothic", FaceScript::Hang, Letterform::Sans),
            ("Batang", FaceScript::Hang, Letterform::Serif),
            ("SimSun", FaceScript::Hans, Letterform::Serif),
            ("MingLiU", FaceScript::Hant, Letterform::Serif),
        ] {
            let pool: Vec<&str> = metric_siblings_of(family).map(|(name, _)| name).collect();
            assert!(!pool.is_empty(), "{family} has no siblings at all");
            assert!(
                !pool.iter().any(|name| name.eq_ignore_ascii_case(family)),
                "{family} is its own sibling"
            );
            for name in pool {
                assert_eq!(
                    script_of_family(name),
                    Some(script),
                    "{name} is in {family}'s pool"
                );
                assert_eq!(
                    letterform_of_family(name),
                    Some(form),
                    "{name} is in {family}'s pool"
                );
            }
        }
    }

    /// Every row's PANOSE agrees with the script and the letterform
    /// beside it.
    ///
    /// The three columns are filled from different evidence, so a row
    /// where they disagree convicts one of them. This is the only check
    /// on PANOSE that needs no font file, and it is worth having for a
    /// reason the `Consolas` row shows: **a row can be wrong in a way no
    /// request ever reaches.** Its family kind said Latin Hand-written
    /// for a monospace face, and no fallback answer changed, because the
    /// letterform column was already keeping it among the monospaces.
    /// A wrong number in a column [`metric_distance`] reads is a defect
    /// with a trigger rather than a harmless one: the axis masking it
    /// stops masking it the day a row is added.
    ///
    /// **Byte 3 means something different for a CJK face.** Han, kana
    /// and Hangul sit on a fixed grid, so every Gothic and every Mincho
    /// states 9 there and none of them is a monospace in the sense this
    /// catalogue's `Mono` means. The proportion check is therefore Latin
    /// only.
    ///
    /// Six of the ten bytes - weight, contrast, stroke variation, arm
    /// style, letterform, midline and x-height - say nothing the other
    /// two columns can contradict, and checking those needs the faces.
    #[test]
    fn every_panose_agrees_with_its_row() {
        let mut wrong = Vec::new();
        for (family, vector) in known_metric_fonts() {
            let Some(panose) = vector.panose else {
                continue;
            };
            let form = letterform_of_family(family);
            let latin = script_of_family(family) == Some(FaceScript::Latin);
            // Family kind: 2 Latin Text, 3 Latin Hand-written,
            // 4 Latin Decorative.
            match (panose[0], form) {
                (2, Some(Letterform::Script)) => {
                    wrong.push(format!(
                        "{family}: byte 0 is 2, a text face, and the row says Script"
                    ));
                }
                (3 | 4, Some(Letterform::Sans | Letterform::Serif | Letterform::Mono)) => {
                    wrong.push(format!(
                        "{family}: byte 0 is {}, a hand or decorative face, and the row says {:?}",
                        panose[0],
                        form.unwrap_or(Letterform::Sans)
                    ));
                }
                _ => {}
            }
            // Serif style, for a Latin text face: 2..=10 are serif
            // variants and 11..=15 are sans.
            if latin && panose[0] == 2 && panose[1] != 0 {
                let serif_like = (2..=10).contains(&panose[1]);
                match form {
                    Some(Letterform::Serif) if !serif_like => wrong.push(format!(
                        "{family}: byte 1 is {}, a sans, and the row says Serif",
                        panose[1]
                    )),
                    Some(Letterform::Sans) if serif_like => wrong.push(format!(
                        "{family}: byte 1 is {}, a serif, and the row says Sans",
                        panose[1]
                    )),
                    _ => {}
                }
            }
            // Proportion, Latin only: 9 is monospaced.
            if latin {
                match (panose[3], form) {
                    (9, Some(other)) if other != Letterform::Mono => wrong.push(format!(
                        "{family}: byte 3 is 9, monospaced, and the row says {other:?}"
                    )),
                    (stated, Some(Letterform::Mono)) if stated != 0 && stated != 9 => {
                        wrong.push(format!(
                            "{family}: byte 3 is {stated}, not monospaced, and the row says Mono"
                        ));
                    }
                    _ => {}
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Every face in the catalogue has somewhere to fall back to, and
    /// the face it falls back to is one of its own kind.
    ///
    /// The sweep rather than a list: a row added with the wrong script
    /// or the wrong letterform is caught here whoever adds it.
    #[test]
    fn every_face_falls_back_to_its_own_kind() {
        for (family, _) in known_metric_fonts() {
            let near = nearest_sibling(family)
                .unwrap_or_else(|| panic!("{family} has nothing to fall back to"));
            assert_eq!(
                (script_of_family(&near), letterform_of_family(&near)),
                (script_of_family(family), letterform_of_family(family)),
                "{family} would be set in {near}"
            );
        }
    }

    /// A family the catalogue does not hold has no pool: nothing is
    /// known about what it sets.
    #[test]
    fn an_uncatalogued_family_has_no_siblings() {
        assert_eq!(script_of_family("A Face Nobody Has"), None);
        assert_eq!(metric_siblings_of("A Face Nobody Has").count(), 0);
    }

    #[test]
    fn inter_display_is_its_own_face() {
        let display = metric_for_family("Inter Display").expect("Inter Display in catalogue");
        let text = metric_for_family("Inter").expect("Inter in catalogue");
        // The two optical sizes share a cap height and part on the
        // x-height, so a cap bar measured from one is right for the
        // other and a wrap measured from one is not.
        assert!((display.cap_height_ratio - text.cap_height_ratio).abs() < 1e-6);
        assert!(display.x_height_ratio < text.x_height_ratio);
        assert!(display.avg_advance_ratio < text.avg_advance_ratio);
    }

    #[test]
    fn known_catalogue_has_at_least_60_entries() {
        // Sanity check that the static DB covers a wide array of
        // typefaces - Microsoft, Apple, Adobe, Google, Liberation.
        let count = known_metric_fonts().count();
        assert!(count >= 60, "catalogue too small: {count} entries");
    }

    // T1 (KDD-9): effective_ascender_ratio reflects the value that
    // ttf_parser::Face::ascender() returns. For DejaVuSans.ttf this
    // should be a positive ratio well within (0, 1.5].
    #[test]
    fn from_face_effective_ascender_ratio_is_positive() {
        let font_data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("DejaVuSans.ttf not found in the crate's fonts/ folder");
        let face = ttf_parser::Face::parse(&font_data, 0).expect("parse DejaVuSans");
        let mv = FontMetricVector::from_face(&face).expect("metric vector from DejaVuSans");
        assert!(
            mv.effective_ascender_ratio > 0.0 && mv.effective_ascender_ratio <= 1.5,
            "unexpected effective_ascender_ratio: {}",
            mv.effective_ascender_ratio
        );
        assert!(
            mv.effective_descender_ratio > 0.0,
            "unexpected effective_descender_ratio: {}",
            mv.effective_descender_ratio
        );
    }

    // Verify the field name rename: the struct literal compiles with the
    // new names and the old names are gone.
    #[test]
    fn effective_ascender_ratio_field_exists_on_struct() {
        let v = FontMetricVector {
            panose: None,
            weight: 400,
            italic_angle: 0.0,
            effective_ascender_ratio: 0.9,
            effective_descender_ratio: 0.25,
            x_height_ratio: 0.5,
            cap_height_ratio: 0.7,
            avg_advance_ratio: 0.5,
        };
        assert!((v.effective_ascender_ratio - 0.9).abs() < 1e-6);
        assert!((v.effective_descender_ratio - 0.25).abs() < 1e-6);
    }
}
