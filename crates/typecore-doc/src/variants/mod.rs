//! Document variants (`docs/design/deck-inputs.md`, 「문서 변형」): the axes and options of the
//! deck config's `variants`, the variant files under `variants/<axis>/<id>.json`, and the
//! module copies a build of one selection evaluates.
//!
//! A selection's build applies the values and translations of the chosen options' files to
//! copies of the modules that hold their keys: each copy replaces only the literal ranges its
//! keys find, and its [`overlay::OverlayMap`] moves every position of what it evaluates to back
//! to the source as written, so diagnostics, sites and element identities are the ones the
//! source names in every variant. Values two axes give one key are applied in axis order, the
//! later one used. The selection then reaches the evaluated tree
//! ([`slideglance_registry::variants::select`]): `Variant`s keep or drop their children and a
//! size option scales the frames.
//!
//! One edit through a variant build: the variant files are read and their keys resolved
//! against each module's structure index, kept by the module's content in a [`VariantCache`];
//! only a module whose copy changed is transformed again, and only the slides whose evaluated
//! subtree changed are built again. A size option changes every frame, so a change of size
//! lays out every slide.

mod apply;
mod cache;
mod checks;
mod overlay;
mod report;

pub use apply::{Applied, apply};
pub use cache::{ModuleKeys, VariantCache};
pub use overlay::OverlayFiles;
pub use report::{AxisReport, OptionReport, StaleUnit, UnitText, VariantsReport, variants_report};

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use typecore_author::position;
use typecore_author::{Product as AuthorProduct, ProvenanceKey};
use typecore_model::assets::DeckFiles;
use typecore_registry::variants::{
    Axis, Selected, VariantFile, VariantSettings, is_variant_path, variant_path,
};
use typecore_registry::{Code, Diagnostic, Node, Source};
use typecore_script::Evaluated;

use crate::data::DataReport;

/// What a product gives the variant builds: where its configuration is, the components its
/// modules are indexed against, how a translation's text is wrapped in runs, the props whose
/// size value places an element, and what a selection does to the evaluated tree.
pub struct ProductVariants {
    /// The configuration's path among the document's files, which the findings name.
    pub config: &'static str,
    /// The components and library the modules are indexed against.
    pub author: fn() -> AuthorProduct,
    /// The binding a variant build imports the run component as, to wrap a translation's plain
    /// text in runs that state its language.
    pub run_binding: &'static str,
    /// The run component's name, which the binding imports.
    pub run_component: &'static str,
    /// The package the run component is imported from.
    pub run_source: &'static str,
    /// The props whose size value leaves an element's place as the option states it.
    pub place_props: &'static [&'static str],
    /// The tree `root` with the selection applied, told whether a `Variant` stands anywhere in
    /// it.
    pub select: fn(root: Node, selected: &Selected, holds: bool) -> Node,
}

/// A document evaluated in one variant selection: the tree with the selection applied, every
/// position the source's as written, and what the variant settings, files and `Variant`s found.
pub struct VariantEvaluated {
    pub evaluated: Evaluated,
    pub findings: Vec<Diagnostic>,
    /// Each value and translation the selection applied, by module.
    pub overrides: BTreeMap<String, Vec<Override>>,
    /// What the data references of the selection's modules read and found.
    pub data: DataReport,
}

/// A position at the start of `file`.
pub(super) fn file_start(file: &str) -> Source {
    Source {
        file: file.to_string(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
    }
}

/// The position of the first `needle` in the JSON file `file` (its text `text`), or the file's
/// start where it does not occur.
fn json_site(file: &str, text: &str, needle: &str) -> Source {
    match text.find(needle) {
        Some(at) => {
            let (line, column) = position(text, at);
            let (end_line, end_column) = position(text, at + needle.len());
            Source {
                file: file.to_string(),
                line,
                column,
                end_line,
                end_column,
            }
        }
        None => file_start(file),
    }
}

/// The site of a variant file's entry: its key, quoted as the file writes it.
pub(super) fn entry_site(file: &str, text: &str, key: &str) -> Source {
    let quoted = serde_json::to_string(key).unwrap_or_default();
    json_site(file, text, &quoted)
}

/// The deck's variant settings: none without a `variants` entry, and `variant-invalid` at the
/// entry when it does not read as the settings' schema, names an option id twice on an axis, or
/// gives a size that is not a length.
pub fn variant_settings(
    files: &dyn DeckFiles,
    product: &ProductVariants,
    variants: Option<&Value>,
) -> Result<VariantSettings, Box<Diagnostic>> {
    let Some(value) = variants else {
        return Ok(VariantSettings::default());
    };
    let config = product.config;
    let text = files
        .read(config)
        .ok()
        .and_then(|b| String::from_utf8(b.to_vec()).ok())
        .unwrap_or_default();
    let site = || json_site(config, &text, "\"variants\"");
    let invalid =
        |message: String| Box::new(Diagnostic::new(Code::VariantInvalid, message).at(Some(site())));
    let settings: VariantSettings = serde_json::from_value(value.clone())
        .map_err(|e| invalid(format!("{config}: variants: {e}")))?;
    for axis in Axis::ALL {
        let mut seen = BTreeSet::new();
        for (id, _) in settings.options(axis) {
            if !seen.insert(id) {
                return Err(invalid(format!(
                    "variants: the {axis} axis names the option {id:?} twice"
                )));
            }
            if id.is_empty() || id.contains(['/', '\\', ',', '=']) || id.starts_with('.') {
                return Err(invalid(format!(
                    "variants: the {axis} option {id:?} is not a file name: an id names its \
                     file variants/{axis}/<id>.json"
                )));
            }
        }
    }
    for option in &settings.size {
        if option.resolved().is_none() {
            return Err(invalid(format!(
                "variants: the size option {:?} gives {:?} by {:?}: a size is two lengths with \
                 their units",
                option.id, option.width, option.height
            )));
        }
    }
    Ok(settings)
}

/// A variant file as read: its entries, or why it does not read.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ReadFile {
    pub path: String,
    pub text: String,
    pub file: VariantFile,
}

/// Every variant file of the deck, with `variant-invalid` for a file under `variants/` that is
/// not `variants/<axis>/<id>.json` of an axis and option the settings name, and for one that
/// does not read as `catalog/variant.schema.json`.
pub(super) fn variant_files(
    files: &dyn DeckFiles,
    config: &str,
    settings: &VariantSettings,
) -> (BTreeMap<(Axis, String), ReadFile>, Vec<Diagnostic>) {
    let mut out = BTreeMap::new();
    let mut findings = Vec::new();
    for path in files.paths().filter(|p| is_variant_path(p)) {
        let invalid = |message: String, site: Source| {
            Diagnostic::new(Code::VariantInvalid, message).at(Some(site))
        };
        let named = path
            .strip_prefix("variants/")
            .and_then(|rest| rest.split_once('/'))
            .and_then(|(axis, file)| Some((Axis::parse(axis)?, file.strip_suffix(".json")?)))
            .filter(|(_, id)| !id.contains('/'));
        let Some((axis, id)) = named else {
            findings.push(invalid(
                format!(
                    "{path}: a variant file is variants/<axis>/<id>.json, its axis size, \
                     language or audience"
                ),
                file_start(path),
            ));
            continue;
        };
        if !settings.has(axis, id) {
            let known: Vec<&str> = settings.options(axis).into_iter().map(|(i, _)| i).collect();
            findings.push(
                invalid(
                    format!("{path}: the {axis} axis of {config} has no option {id:?}"),
                    file_start(path),
                )
                .expected(known),
            );
            continue;
        }
        let text = match files.read(path) {
            Ok(bytes) => match String::from_utf8(bytes.to_vec()) {
                Ok(t) => t,
                Err(_) => {
                    findings.push(invalid(format!("{path}: not UTF-8"), file_start(path)));
                    continue;
                }
            },
            Err(e) => {
                findings.push(invalid(format!("{path}: {e}"), file_start(path)));
                continue;
            }
        };
        match serde_json::from_str::<VariantFile>(&text) {
            Ok(file) => {
                out.insert(
                    (axis, id.to_string()),
                    ReadFile {
                        path: path.to_string(),
                        text,
                        file,
                    },
                );
            }
            Err(e) => {
                let line = u32::try_from(e.line()).unwrap_or(1).max(1);
                let column = u32::try_from(e.column()).unwrap_or(1).max(1);
                findings.push(invalid(
                    format!("{path}: {e}"),
                    Source {
                        file: path.to_string(),
                        line,
                        column,
                        end_line: line,
                        end_column: column,
                    },
                ));
            }
        }
    }
    (out, findings)
}

/// Where a variant value or translation was applied: the key, the variant file, and the range
/// it replaced in the source as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Override {
    pub key: String,
    /// The variant file's deck path.
    pub file: String,
    /// The replaced range in the module as written.
    #[serde(skip)]
    #[schemars(skip)]
    pub range: Range<usize>,
}

/// One language option's translations, read through the variant settings and the provenance
/// keys: each entry of its file whose key names a paragraph the source holds now, with that
/// paragraph's text as the source writes it now.
pub(crate) struct LanguageTexts {
    /// The variant file's deck path and its text.
    pub path: String,
    pub text: String,
    /// The option's language tag, its id where it states none.
    pub lang: String,
    /// `(key, source text now, translation)` of each entry that finds its paragraph.
    pub entries: Vec<(String, String, String)>,
}

/// The translations of every language option of the deck, by the configuration's `variants`.
/// A file, an entry or a key that does not read is the variant check's to report
/// (`variant-invalid`, `override-unresolved`).
pub(crate) fn language_texts(
    files: &dyn DeckFiles,
    product: &ProductVariants,
    variants: Option<&Value>,
) -> Vec<LanguageTexts> {
    let Ok(settings) = variant_settings(files, product, variants) else {
        return Vec::new();
    };
    let mut cache = VariantCache::default();
    let mut out = Vec::new();
    for option in &settings.language {
        let path = variant_path(Axis::Language, &option.id);
        let Some(text) = files
            .read(&path)
            .ok()
            .and_then(|b| String::from_utf8(b.to_vec()).ok())
        else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<VariantFile>(&text) else {
            continue;
        };
        let mut entries = Vec::new();
        for (key_text, translation) in &file.texts {
            let Ok(key) = key_text.parse::<ProvenanceKey>() else {
                continue;
            };
            let Some(module) = cache.module(files, &key.module, (product.author)()) else {
                continue;
            };
            if let Some(unit) = module.units.iter().find(|u| u.key == key) {
                entries.push((
                    key_text.clone(),
                    unit.text.clone(),
                    translation.text.clone(),
                ));
            }
        }
        out.push(LanguageTexts {
            path,
            text,
            lang: option.lang.clone().unwrap_or_else(|| option.id.clone()),
            entries,
        });
    }
    out
}
