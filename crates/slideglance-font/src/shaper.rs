//! A face's parsed tables and its shaper, made once and kept with the
//! face.
//!
//! Parsing a face walks its table directory and reads the tables every
//! question needs, which on a CJK collection is not the cheap walk it is on
//! a Latin face: a table cell typed into asked the parse again for every
//! glyph index, ascender and line height it read, and the parses were a
//! fifth of drawing the table (1,811 of 8,399 samples). The parsed face
//! borrows the bytes, so it is kept beside them, and a caller is handed a
//! copy of it, which is a handful of slices.
//!
//! Making a `rustybuzz::Face` reads the face's `GSUB`, `GPOS`, `GDEF`,
//! `morx` and `kerx` tables and collects the coverage of every lookup in
//! them into accelerators, which on a CJK face is thousands of glyphs per
//! lookup. [`crate::shaping::shape_with_context`] made one for every
//! string it shaped, and a paragraph being typed shapes each of its words
//! again on every letter: measured on a five-line Korean paragraph, the
//! making was 93% of the shaping's samples (9,332 of 10,008). The shaper
//! depends on nothing but the face's bytes, its index and its pinned axes,
//! all fixed for a [`crate::opentype::FontFace`], so the face keeps the
//! one it made.
//!
//! A shaping plan (`rustybuzz::ShapePlan`) is kept beside it for each
//! direction, script, language and set of features the face has been
//! asked to shape: making one compiles the feature map against the same
//! tables and is most of what remains once the shaper is kept.
//!
//! Neither changes what is shaped. `rustybuzz::shape` is the plan made
//! from the buffer's properties and the features, then
//! `rustybuzz::shape_with_plan`, and this is the same two calls with the
//! plan made once per key.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use rustybuzz::{Direction, Feature, Language, Script, ShapePlan};
use ttf_parser::{Face, Tag};

type Shaper<'a> = rustybuzz::Face<'a>;
type Parsed<'a> = Face<'a>;

self_cell::self_cell!(
    /// The font bytes and the face parsed from them.
    struct OwnedFace {
        owner: Arc<Vec<u8>>,

        #[covariant]
        dependent: Parsed,
    }
);

self_cell::self_cell!(
    /// The font bytes and the shaper borrowing them.
    struct OwnedShaper {
        owner: Arc<Vec<u8>>,

        #[covariant]
        dependent: Shaper,
    }
);

/// What a plan is made for: everything `ShapePlan::new` reads except the
/// face.
///
/// The features are keyed whole, their ranges included: making the plan
/// reads only each feature's tag, value and whether it is global, but the
/// plan keeps its own copy of the features and sets each non-global one's
/// mask over that copy's range when it shapes a buffer. A plan made for a
/// feature over one range therefore shapes another buffer as if the
/// feature covered that range, so it is reused only where the ranges are
/// the same.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PlanKey {
    pub direction: Direction,
    pub script: Option<Script>,
    pub language: Option<Language>,
    pub features: Vec<(Tag, u32, u32, u32)>,
}

impl PlanKey {
    /// The key of a plan for `features` over a buffer read as
    /// `direction`, `script` and `language`.
    pub fn new(
        direction: Direction,
        script: Option<Script>,
        language: Option<Language>,
        features: &[Feature],
    ) -> Self {
        Self {
            direction,
            script,
            language,
            features: features
                .iter()
                .map(|f| (f.tag, f.value, f.start, f.end))
                .collect(),
        }
    }
}

/// How many plans a face keeps before it starts again. The features a
/// caller turns off are ranged over the string being shaped, so there is
/// a key per string length a script is shaped at; the limit keeps a long
/// session's keys from growing without end.
const PLAN_LIMIT: usize = 512;

/// A face's parsed tables, its shaper and its plans, made on first use.
#[derive(Default)]
pub(crate) struct ShaperCache {
    parsed: OnceLock<Option<OwnedFace>>,
    shaper: OnceLock<Option<OwnedShaper>>,
    plans: Mutex<HashMap<PlanKey, Arc<ShapePlan>>>,
    kerns: OnceLock<bool>,
}

impl fmt::Debug for ShaperCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShaperCache")
            .field("parsed", &self.parsed.get().is_some())
            .field("shaper", &self.shaper.get().is_some())
            .finish_non_exhaustive()
    }
}

/// Face `face_index` of `bytes` with `variations` pinned.
fn parse<'a>(
    bytes: &'a [u8],
    face_index: u32,
    variations: &[(Tag, f32)],
) -> Result<Face<'a>, ttf_parser::FaceParsingError> {
    let mut face = Face::parse(bytes, face_index)?;
    for &(tag, value) in variations {
        face.set_variation(tag, value);
    }
    Ok(face)
}

impl ShaperCache {
    /// Face `face_index` of `data` with `variations` pinned, parsed on the
    /// first call; `None` where the bytes do not parse.
    pub fn parsed(
        &self,
        data: &Arc<Vec<u8>>,
        face_index: u32,
        variations: &[(Tag, f32)],
    ) -> Option<&Face<'_>> {
        self.parsed
            .get_or_init(|| {
                OwnedFace::try_new(Arc::clone(data), |bytes| {
                    parse(bytes, face_index, variations)
                })
                .ok()
            })
            .as_ref()
            .map(OwnedFace::borrow_dependent)
    }

    /// The shaper of face `face_index` of `data` with `variations` pinned,
    /// made on the first call; `None` where the bytes do not parse, which
    /// a face made through `FontFace::from_shared` has already ruled out.
    pub fn shaper(
        &self,
        data: &Arc<Vec<u8>>,
        face_index: u32,
        variations: &[(Tag, f32)],
    ) -> Option<&Shaper<'_>> {
        self.shaper
            .get_or_init(|| {
                OwnedShaper::try_new(Arc::clone(data), |bytes| {
                    parse(bytes, face_index, variations).map(rustybuzz::Face::from_face)
                })
                .ok()
            })
            .as_ref()
            .map(OwnedShaper::borrow_dependent)
    }

    /// Whether the face's kerning is read when a run asks for it,
    /// decided by `decide` on the first call.
    pub fn kerns(&self, decide: impl FnOnce() -> bool) -> bool {
        *self.kerns.get_or_init(decide)
    }

    /// The plan for `key` on `shaper`, made from `features` on the first
    /// call for that key.
    pub fn plan(&self, shaper: &Shaper<'_>, key: PlanKey, features: &[Feature]) -> Arc<ShapePlan> {
        let mut plans = self
            .plans
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if plans.len() >= PLAN_LIMIT && !plans.contains_key(&key) {
            plans.clear();
        }
        let made = plans.entry(key).or_insert_with_key(|key| {
            Arc::new(ShapePlan::new(
                shaper,
                key.direction,
                key.script,
                key.language.as_ref(),
                features,
            ))
        });
        Arc::clone(made)
    }
}
