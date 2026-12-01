//! The variants report: each axis's options with the state of their files.

use schemars::JsonSchema;
use serde::Serialize;
use typecore_registry::variants::{Axis, PageSetting, VariantSelection};
use typecore_registry::{Code, Diagnostic};

use serde_json::Value;
use typecore_model::assets::DocumentFiles;

use super::{ProductVariants, VariantCache, apply, variant_files, variant_settings};

/// One option's state, as the variants report gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct OptionReport {
    pub id: String,
    pub label: String,
    /// The values its file gives.
    pub values: usize,
    /// The translations its file gives.
    pub texts: usize,
    /// The keys of its file that find no literal now.
    pub unresolved: Vec<String>,
    /// The paragraphs with no translation (a language option).
    pub missing: Vec<UnitText>,
    /// The paragraphs whose source text changed since they were translated.
    pub stale: Vec<StaleUnit>,
}

/// A paragraph by its key and its source text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnitText {
    pub key: String,
    pub text: String,
}

/// A paragraph translated from a text the source no longer reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StaleUnit {
    pub key: String,
    /// The source text now.
    pub text: String,
    /// The source text the translation was made from.
    pub translated_from: String,
}

/// One axis with its options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AxisReport {
    pub axis: Axis,
    pub options: Vec<OptionReport>,
}

/// The document's variants: the axes and their options with the state of each option's file,
/// and what the settings and the files found.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct VariantsReport {
    pub axes: Vec<AxisReport>,
    pub diagnostics: Vec<Diagnostic>,
}

/// The variants report of a document's files, by the configuration's `variants`.
pub fn variants_report<S: PageSetting + 'static>(
    files: &dyn DocumentFiles,
    product: &'static ProductVariants<S>,
    variants: Option<&Value>,
) -> VariantsReport {
    let mut cache = VariantCache::default();
    let settings = match variant_settings(files, product, variants) {
        Ok(s) => s,
        Err(d) => {
            return VariantsReport {
                axes: Vec::new(),
                diagnostics: vec![*d],
            };
        }
    };
    let (read, mut diagnostics) = variant_files(files, product.config, &settings);
    let mut axes = Vec::new();
    for axis in Axis::ALL {
        let mut options = Vec::new();
        for (id, label) in settings.options(axis) {
            let mut selection = VariantSelection::default();
            selection.set(axis, Some(id.to_string()));
            let applied = apply(files, product, variants, &selection, &mut cache);
            let file = read.get(&(axis, id.to_string()));
            options.push(OptionReport {
                id: id.to_string(),
                label: label.to_string(),
                values: file.map_or(0, |f| f.file.values.len()),
                texts: file.map_or(0, |f| f.file.texts.len()),
                unresolved: applied.unresolved,
                missing: applied.missing,
                stale: applied.stale,
            });
            // The findings of the settings and of every file once, each option's own after them;
            // the paragraphs left untranslated are listed by option above.
            for d in applied.findings {
                if d.code != Code::TranslationMissing && !diagnostics.contains(&d) {
                    diagnostics.push(d);
                }
            }
        }
        axes.push(AxisReport { axis, options });
    }
    VariantsReport { axes, diagnostics }
}
