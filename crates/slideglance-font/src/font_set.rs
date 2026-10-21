//! A measurer over exactly the faces a document is built with.
//!
//! A layout engine that sizes boxes with a set of font files, and the
//! renderer that draws the package into those boxes, measure with the
//! measurer built here from the same files. Nothing else takes part: no
//! host face, no canvas, no platform-specific fallback chain. The same
//! files therefore wrap the same words at the same places on every
//! platform.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use crate::app_fonts::{AppFonts, DeckFontResolver};
use crate::cjk_fallback::CjkPlatform;
#[cfg(not(target_arch = "wasm32"))]
use crate::font_file::FontFile;
use crate::font_report::FontReport;
#[cfg(not(target_arch = "wasm32"))]
use crate::font_resolver::normalize_font_name;
use crate::font_resolver::{
    BufferFontResolver, FontVariantResolver, LastResortResolver, standard_resolver_chain,
    standard_resolver_chain_reporting,
};
use crate::mapping::{FontMapping, default_font_mapping};
use crate::opentype::{FontError, FontFace};
use crate::text_measurer::OpentypeTextMeasurer;

/// `OS/2.usWeightClass` from which a face fills a family's bold slot.
/// PPTX `<a:rPr b="1">` maps to CSS weight 700, and faces label
/// themselves anywhere from 600 (Semibold) up.
const BOLD_WEIGHT_CUTOFF: u16 = 600;
/// How far an italic face is pushed from a slot's target weight, so an
/// upright face of any weight takes the slot before it.
const ITALIC_DISTANCE: u32 = 1000;
/// How far a face of a collection is pushed from a slot when it does not
/// report the family the caller labelled the file with, so a face that
/// does takes the slot before it whatever its weight.
const FOREIGN_NAME_DISTANCE: u32 = 10_000;

/// One font file of a set, with the family name it is registered under
/// when the caller names one.
#[derive(Clone, Debug)]
pub struct SetFont {
    /// The TTF, OTF or TTC bytes.
    pub bytes: Arc<Vec<u8>>,
    /// The family the file is registered under in place of the names its
    /// faces report; `None` registers every face under its own names.
    pub family: Option<String>,
}

/// The resolver chain a deck is measured and drawn through: the deck's own faces, the faces
/// installed on the machine where `app` reads them, then the app set reached through the
/// substitution table, then the app set's last-resort faces.
///
/// `fonts` are the deck's faces (its `fonts/` folder and its embedded faces), each registered
/// under every name it reports; of two faces equally near for one name the later one wins,
/// so the faces of higher priority come last. A family they do not carry is looked up among
/// the installed faces ([`AppFonts::with_installed`]) and then in `app`; one neither carries
/// is mapped through [`crate::mapping::default_font_mapping`] onto an app family and read from
/// `app`; the glyph-link lists measured in PowerPoint for Mac follow; a run nothing answers for
/// ends in [`AppFonts::last_resort_faces`]. Without installed faces every step reads only the
/// faces handed in, so the same deck and the same set resolve alike on every machine and in
/// WASM; a substitute is never taken from the installed faces, so with them only the families
/// the deck names may resolve otherwise elsewhere.
///
/// A layout measures through [`crate::PairedTextMeasurer`] over this chain and the renderer
/// draws through the same chain, so one name reaches one face on both sides. `report` records
/// which step answered for each family.
///
/// # Errors
///
/// [`FontError`] when one of the deck's files does not parse.
pub fn deck_resolver(
    fonts: &[SetFont],
    app: &Arc<AppFonts>,
    report: &Arc<FontReport>,
) -> Result<impl FontVariantResolver + Send + Sync + 'static, FontError> {
    let parsed = parse_all(fonts)?;
    Ok(deck_resolver_parsed(&parsed, app, report))
}

/// [`deck_resolver`] over files parsed before ([`ParsedSetFont::parse`]): a caller that builds
/// the chain again from the same files keeps them parsed, and their faces keep what they
/// computed for the chain before (the shaper and its plans).
pub fn deck_resolver_parsed(
    fonts: &[Arc<ParsedSetFont>],
    app: &Arc<AppFonts>,
    report: &Arc<FontReport>,
) -> impl FontVariantResolver + Send + Sync + 'static + use<> {
    let deck = DeckFontResolver::new(keyed_parsed(fonts), Arc::clone(app)).with_report(report);
    let chain = standard_resolver_chain_reporting(
        deck,
        default_font_mapping(),
        CjkPlatform::MacOs,
        Arc::clone(report),
    );
    LastResortResolver::new(chain, app.last_resort_faces(), Arc::clone(report))
}

/// What a deck's chain is made of ([`deck_resolver_parsed`]): its own parsed faces, the app
/// set and the substitution table. A caller that wants one drawing's answers alone makes a
/// chain for that drawing ([`DeckFaceSet::chain`]) with a report of its own: the faces are
/// shared, so making it costs a lookup table of the deck's own faces and no parsing.
#[derive(Clone)]
pub struct DeckFaceSet {
    fonts: Vec<Arc<ParsedSetFont>>,
    app: Arc<AppFonts>,
    mapping: FontMapping,
}

impl DeckFaceSet {
    /// The deck's own faces `fonts` (its `fonts/` folder's and its embedded ones, of higher
    /// priority last) ahead of `app`.
    #[must_use]
    pub fn new(fonts: Vec<Arc<ParsedSetFont>>, app: Arc<AppFonts>) -> Self {
        Self {
            fonts,
            app,
            mapping: default_font_mapping(),
        }
    }

    /// A chain over the set recording into `report`, as [`deck_resolver_parsed`] makes it.
    #[must_use]
    pub fn chain(
        &self,
        report: &Arc<FontReport>,
    ) -> impl FontVariantResolver + Send + Sync + 'static + use<> {
        deck_resolver_parsed(&self.fonts, &self.app, report)
    }

    /// The substitution table the chain maps an Office family through.
    #[must_use]
    pub fn mapping(&self) -> &FontMapping {
        &self.mapping
    }

    /// The app set the chain reads.
    #[must_use]
    pub fn app(&self) -> &Arc<AppFonts> {
        &self.app
    }
}

impl fmt::Debug for DeckFaceSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeckFaceSet")
            .field("fonts", &self.fonts.len())
            .finish_non_exhaustive()
    }
}

/// One font file of a set with every face of it parsed, and the family it is registered
/// under when the caller names one.
#[derive(Clone, Debug)]
pub struct ParsedSetFont {
    /// Each face in file order, with whether it is italic.
    faces: Vec<(FontFace, bool)>,
    family: Option<String>,
}

impl ParsedSetFont {
    /// Every face of `font`.
    ///
    /// # Errors
    ///
    /// [`FontError`] when a face does not parse.
    pub fn parse(font: &SetFont) -> Result<Self, FontError> {
        let face_count = ttf_parser::fonts_in_collection(&font.bytes).unwrap_or(1);
        let faces = (0..face_count)
            .map(|idx| {
                let face = FontFace::from_shared(Arc::clone(&font.bytes), idx)?;
                let italic = ttf_parser::Face::parse(&font.bytes, idx)
                    .map_err(FontError::Parse)?
                    .is_italic();
                Ok((face, italic))
            })
            .collect::<Result<_, FontError>>()?;
        Ok(ParsedSetFont {
            faces,
            family: font.family.clone(),
        })
    }

    /// Every face of `file` from its header tables, registered under its own names: the
    /// file itself is read when a face is first measured or drawn with.
    ///
    /// # Errors
    ///
    /// [`FontError`] when a face's header tables do not parse.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn from_file(file: &Arc<FontFile>) -> Result<Self, FontError> {
        let faces = (0..file.face_count())
            .map(|idx| {
                let face = FontFace::from_file(Arc::clone(file), idx)?;
                let italic = face.header_is_italic();
                Ok((face, italic))
            })
            .collect::<Result<_, FontError>>()?;
        Ok(ParsedSetFont {
            faces,
            family: None,
        })
    }

    /// Every name the file's faces are registered under, as [`normalize_font_name`] spells
    /// them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn normalized_names(&self) -> BTreeSet<String> {
        self.faces
            .iter()
            .flat_map(|(face, _)| face.registered_names())
            .map(|name| normalize_font_name(&name))
            .collect()
    }
}

fn parse_all(fonts: &[SetFont]) -> Result<Vec<Arc<ParsedSetFont>>, FontError> {
    fonts
        .iter()
        .map(|font| ParsedSetFont::parse(font).map(Arc::new))
        .collect()
}

/// The measurer over `fonts` and nothing else.
///
/// Every face of every file is registered under every family name it
/// reports (or the caller's family): the regular slot of a family goes
/// to the face whose weight is nearest 400 and the bold slot to the one
/// nearest 700, an italic face losing either tie, a face of a labelled
/// collection that does not report the label losing to one that does,
/// and a later file wins an exact tie so a deck's own copy of a bundled
/// family measures. The
/// resolver chain around the faces carries no font mapping and the
/// platform-neutral CJK fallback, so a family missing from the set
/// resolves the same way on every platform.
///
/// # Errors
///
/// [`FontError`] when a file does not parse.
/// The set's faces keyed by every family name they report, the nearer
/// weight winning each key.
fn keyed_buffer(fonts: &[SetFont]) -> Result<BufferFontResolver, FontError> {
    Ok(keyed_parsed(&parse_all(fonts)?))
}

/// [`keyed_buffer`] over parsed files.
pub(crate) fn keyed_parsed(fonts: &[Arc<ParsedSetFont>]) -> BufferFontResolver {
    let mut regular: BTreeMap<String, (u32, FontFace)> = BTreeMap::new();
    let mut bold: BTreeMap<String, (u32, FontFace)> = BTreeMap::new();
    // Every face in file order, for `declared_faces`: the slots above
    // are keyed by name, and a character the run's face lacks is looked
    // for in the faces in the order the files were handed over.
    let mut in_file_order: Vec<FontFace> = Vec::new();
    for font in fonts {
        for (face, italic) in &font.faces {
            let (face, italic) = (face.clone(), *italic);
            let weight = face.weight();
            in_file_order.push(face.clone());
            let names = face.registered_names();
            // A face of a collection that does not report the caller's
            // family itself loses to one that does: `msyh.ttc` labelled
            // `Microsoft YaHei` holds `Microsoft YaHei UI` too, whose
            // metrics differ.
            let (keys, foreign): (Vec<String>, bool) = if let Some(family) = font.family.as_ref() {
                let own = names.iter().any(|name| name.eq_ignore_ascii_case(family));
                (vec![family.clone()], !own)
            } else {
                (names, false)
            };
            let (slot, target) = if weight >= BOLD_WEIGHT_CUTOFF {
                (&mut bold, 700_i32)
            } else {
                (&mut regular, 400_i32)
            };
            let distance = (i32::from(weight) - target).unsigned_abs()
                + if italic { ITALIC_DISTANCE } else { 0 }
                + if foreign { FOREIGN_NAME_DISTANCE } else { 0 };
            for key in keys {
                let better = slot.get(&key).is_none_or(|(d, _)| distance <= *d);
                if better {
                    slot.insert(key, (distance, face.clone()));
                }
            }
        }
    }
    let mut buffer = BufferFontResolver::new();
    for face in in_file_order {
        buffer.declare(Arc::new(face));
    }
    for (key, (_, face)) in regular {
        buffer.insert(key, face);
    }
    for (key, (_, face)) in bold {
        buffer.insert_bold_variant(key, face);
    }
    buffer
}

/// A measurer over `fonts` and nothing else.
///
/// # Errors
///
/// [`FontError`] when a file does not parse.
pub fn font_set_measurer(fonts: &[SetFont]) -> Result<OpentypeTextMeasurer, FontError> {
    let resolver =
        standard_resolver_chain(keyed_buffer(fonts)?, FontMapping::new(), CjkPlatform::Other);
    // No fallback faces, deliberately: a run whose family is missing
    // would otherwise be measured against a face the caller excluded on
    // purpose. The pinned set measures and nothing else does, which is
    // what lets the same files wrap the same words at the same places on
    // every platform.
    Ok(OpentypeTextMeasurer::with_resolver(resolver, Vec::new()))
}

/// [`font_set_measurer`], recording into `report` which step answered
/// for each family it is asked for.
///
/// The faces and the answers are the same. What is added is the label:
/// a family no face of the set carries leaves a
/// [`crate::FontStep::Unresolved`] row, so a caller can say that a run
/// was sized by the faceless estimate rather than by a face. Nothing
/// else in the output tells the two apart, and the difference between
/// them is a tenth to a seventh of every line.
///
/// The fallback list stays empty, so this answers exactly what
/// [`font_set_measurer`] answers.
///
/// # Errors
///
/// [`FontError`] when a file does not parse.
pub fn font_set_measurer_reporting(
    fonts: &[SetFont],
    report: &Arc<FontReport>,
) -> Result<OpentypeTextMeasurer, FontError> {
    let chain = standard_resolver_chain_reporting(
        keyed_buffer(fonts)?,
        FontMapping::new(),
        CjkPlatform::Other,
        Arc::clone(report),
    );
    // Empty, for the reason in `font_set_measurer`: this link is here to
    // name the run that ran out of candidates, not to give it a face.
    let labelled = LastResortResolver::new(chain, Vec::new(), Arc::clone(report));
    Ok(OpentypeTextMeasurer::with_resolver(labelled, Vec::new()))
}
