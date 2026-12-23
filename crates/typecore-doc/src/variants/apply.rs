//! What one selection makes of a document's files: the values and translations of the chosen
//! options' files resolved against the modules as they are now, and the module copies they
//! make.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use serde_json::Value;
use typecore_author::{ProvenanceKey, ValuePath, translate_unit};
use typecore_author::{position, resolve_element, resolve_value};
use typecore_model::assets::DocumentFiles;
use typecore_registry::variants::{Axis, VariantSelection, holds_variant};
use typecore_registry::variants::{PageSetting, Selected, VariantSettings};
use typecore_registry::{Code, Diagnostic, Node, Source};
use typecore_script::{Evaluated, Renewed};

use super::checks::{kind_of, literal_text, same_kind, variant_findings};
use super::overlay::{OverlayMap, Overlays};
use super::report::{StaleUnit, UnitText};
use super::{
    Override, ProductVariants, ReadFile, VariantCache, VariantEvaluated, entry_site, file_start,
    variant_files, variant_settings,
};
use crate::data::DataReport;
use crate::{DocError, Overlaid, is_module};

use super::OverlayFiles;

/// What a selection makes of a document's files: the module copies, what the variant files and the
/// settings found, and what the tree is fitted to.
pub struct Applied<S: PageSetting + 'static> {
    /// What the product gives the build.
    pub product: &'static ProductVariants<S>,
    pub overlays: Overlays,
    pub findings: Vec<Diagnostic>,
    pub size: Option<S>,
    /// The elements whose frame the size option's values wrote, by where they were written.
    pub framed: BTreeSet<(String, u32, u32)>,
    /// Each applied value and translation, by module.
    pub overrides: BTreeMap<String, Vec<Override>>,
    pub settings: VariantSettings<S>,
    /// The keys that found no literal.
    pub unresolved: Vec<String>,
    /// The paragraphs left untranslated in a language option.
    pub missing: Vec<UnitText>,
    /// The paragraphs translated from a text the source no longer reads.
    pub stale: Vec<StaleUnit>,
}

impl<S: PageSetting + 'static> Applied<S> {
    /// What a selection makes of nothing yet: no copy, no finding.
    fn of(product: &'static ProductVariants<S>) -> Self {
        Applied {
            product,
            overlays: Overlays::default(),
            findings: Vec::new(),
            size: None,
            framed: BTreeSet::new(),
            overrides: BTreeMap::new(),
            settings: VariantSettings::default(),
            unresolved: Vec::new(),
            missing: Vec::new(),
            stale: Vec::new(),
        }
    }

    /// What the copies evaluated to, its positions moved to the sources as written and the
    /// selection applied, with the findings of the files and of the tree's `Variant`s.
    pub fn finish(self, evaluated: Evaluated, selection: &VariantSelection) -> VariantEvaluated {
        let holds = holds_variant(&evaluated.root);
        self.finish_holding(evaluated, selection, holds)
    }

    /// [`Applied::finish`], told whether a `Variant` stands anywhere in the tree.
    pub fn finish_holding(
        self,
        evaluated: Evaluated,
        selection: &VariantSelection,
        holds: bool,
    ) -> VariantEvaluated {
        let mut evaluated = self.overlays.evaluated(evaluated);
        let mut findings = self.findings;
        if holds {
            findings.extend(variant_findings(
                &evaluated.root,
                self.product.config,
                &self.settings,
            ));
        }
        let selected = Selected {
            selection: selection.clone(),
            size: self.size,
            framed: self.framed,
        };
        let root = std::mem::replace(&mut evaluated.root, Node::new(""));
        evaluated.root = (self.product.select)(root, &selected, holds);
        // A tree the selection can change is not the one the evaluation told its places of.
        if holds || !selection.is_default() {
            evaluated.renewed = Renewed::whole();
        }
        VariantEvaluated {
            evaluated,
            findings,
            overrides: self.overrides,
            data: DataReport::default(),
        }
    }

    /// What the data references of the copies read and found, every position moved to the
    /// sources as written.
    pub fn data_report(&self, mut report: DataReport) -> DataReport {
        for d in &mut report.diagnostics {
            self.overlays.diagnostic(d);
        }
        for u in &mut report.uses {
            self.overlays.source(&mut u.site);
        }
        report
    }

    /// A failed evaluation of the copies, its diagnostics placed in the sources as written.
    pub fn script_error(&self, e: DocError) -> DocError {
        match e {
            DocError::Script(typecore_script::ScriptError::Runtime(mut ds)) => {
                for d in &mut ds {
                    self.overlays.diagnostic(d);
                }
                DocError::Script(typecore_script::ScriptError::Runtime(ds))
            }
            DocError::Author(mut ds) => {
                for d in &mut ds {
                    self.overlays.diagnostic(d);
                }
                DocError::Author(ds)
            }
            other => other,
        }
    }
}

/// A replacement in one module.
struct Pending {
    range: Range<usize>,
    text: String,
    anchors: Vec<(usize, usize)>,
    wraps: bool,
    key: String,
    file: String,
    /// For a size value of a frame, where its element starts.
    framed: Option<usize>,
}

/// What `selection` makes of `files`: `variant-invalid` for a selection naming an axis option
/// the settings lack, and for the findings of the settings and the files; the values and
/// translations of the chosen options applied to module copies, `override-unresolved` for a key
/// that finds no literal now, `translation-stale` for a translation whose source text changed,
/// and, for a language option, `translation-missing` at each paragraph with no translation.
pub fn apply<S: PageSetting + 'static>(
    files: &dyn DocumentFiles,
    product: &'static ProductVariants<S>,
    variants: Option<&Value>,
    selection: &VariantSelection,
    cache: &mut VariantCache,
) -> Applied<S> {
    let mut applied = Applied::of(product);
    cache.retain(files);
    let config = product.config;
    let settings = match variant_settings(files, product, variants) {
        Ok(s) => s,
        Err(d) => {
            applied.findings.push(*d);
            return applied;
        }
    };
    let (read, mut findings) = variant_files(files, config, &settings);
    for (axis, id) in selection.chosen() {
        if !settings.has(axis, id) {
            let known: Vec<&str> = settings.options(axis).into_iter().map(|(i, _)| i).collect();
            findings.push(
                Diagnostic::new(
                    Code::VariantInvalid,
                    format!("the {axis} axis of {config} has no option {id:?}"),
                )
                .at(Some(file_start(config)))
                .expected(known),
            );
        }
    }
    if findings.iter().any(Diagnostic::is_error) {
        applied.findings = findings;
        applied.settings = settings;
        return applied;
    }
    applied.size = selection
        .size
        .as_deref()
        .and_then(|id| settings.size(id))
        .cloned();
    let lang = selection
        .language
        .as_deref()
        .and_then(|id| settings.language(id))
        .and_then(|o| o.lang.clone());
    let mut run = Run {
        files,
        cache,
        applied,
        findings,
        pending: BTreeMap::new(),
        translated: BTreeSet::new(),
    };
    for (axis, id) in selection.chosen() {
        let Some(file) = read.get(&(axis, id.to_string())) else {
            continue;
        };
        run.values(axis, file);
        let lang_here = if axis == Axis::Language {
            lang.as_deref()
        } else {
            None
        };
        run.texts(file, lang_here);
    }
    if selection.language.is_some() {
        run.missing();
    }
    run.copies();
    let Run {
        mut applied,
        findings,
        ..
    } = run;
    applied.findings = findings;
    applied.settings = settings;
    applied
}

/// One [`apply`] under way: the replacements found so far, by module and key.
struct Run<'a, S: PageSetting + 'static> {
    files: &'a dyn DocumentFiles,
    cache: &'a mut VariantCache,
    applied: Applied<S>,
    findings: Vec<Diagnostic>,
    /// Every replacement by module, a later axis's of one key replacing an earlier one's.
    pending: BTreeMap<String, BTreeMap<String, Pending>>,
    /// The keys of the paragraphs a translation was applied to.
    translated: BTreeSet<String>,
}

impl<S: PageSetting + 'static> Run<'_, S> {
    /// The key of an entry, or `variant-invalid` where it is none or is of the other list's kind
    /// (`$text` only in `texts`).
    fn key(&mut self, text: &str, site: Source, translation: bool) -> Option<ProvenanceKey> {
        match text.parse::<ProvenanceKey>() {
            Ok(k) if (k.value == ValuePath::Text) == translation => Some(k),
            Ok(_) => {
                let why = if translation {
                    format!("{text}: a translation's key ends in @$text")
                } else {
                    format!("{text}: a paragraph's text goes in `texts`, not `values`")
                };
                self.findings
                    .push(Diagnostic::new(Code::VariantInvalid, why).at(Some(site)));
                None
            }
            Err(e) => {
                self.findings
                    .push(Diagnostic::new(Code::VariantInvalid, e.0).at(Some(site)));
                None
            }
        }
    }

    fn unresolved(&mut self, key: &str, file: &str, site: Source) {
        self.findings.push(unresolved(key, file, site));
        self.applied.unresolved.push(key.to_string());
    }

    /// The values of one option's file.
    fn values(&mut self, axis: Axis, file: &ReadFile) {
        for (key_text, value) in &file.file.values {
            let site = || entry_site(&file.path, &file.text, key_text);
            let Some(key) = self.key(key_text, site(), false) else {
                continue;
            };
            let Some(module) =
                self.cache
                    .module(self.files, &key.module, (self.applied.product.author)())
            else {
                self.unresolved(key_text, &file.path, site());
                continue;
            };
            let Some(index) = &module.index else {
                // The module does not parse: its own `syntax` diagnostics say why.
                continue;
            };
            let Some(written) = resolve_value(index, &key) else {
                self.unresolved(key_text, &file.path, site());
                continue;
            };
            if !same_kind(written, value) {
                let message = format!(
                    "{key_text}: the source writes {}, and {} gives {value}",
                    kind_of(written),
                    file.path
                );
                self.findings
                    .push(Diagnostic::new(Code::VariantInvalid, message).at(Some(site())));
                continue;
            }
            let range = written.range();
            let framed = (axis == Axis::Size
                && !key.steps.is_empty()
                && key
                    .value
                    .prop()
                    .is_some_and(|p| self.applied.product.place_props.contains(&p)))
            .then(|| resolve_element(index, &key).map(|e| index.elements[e].ranges.range.start))
            .flatten();
            let pending = Pending {
                text: literal_text(&module.source, &range, value),
                range,
                anchors: Vec::new(),
                wraps: false,
                key: key_text.clone(),
                file: file.path.clone(),
                framed,
            };
            self.pending
                .entry(key.module.clone())
                .or_default()
                .insert(key_text.clone(), pending);
        }
    }

    /// The translations of one option's file, run with `lang` where the option is a language.
    fn texts(&mut self, file: &ReadFile, lang: Option<&str>) {
        for (key_text, translation) in &file.file.texts {
            let site = || entry_site(&file.path, &file.text, key_text);
            let Some(key) = self.key(key_text, site(), true) else {
                continue;
            };
            let Some(module) =
                self.cache
                    .module(self.files, &key.module, (self.applied.product.author)())
            else {
                self.unresolved(key_text, &file.path, site());
                continue;
            };
            let Some(index) = &module.index else {
                continue;
            };
            let Some(unit) = module.units.iter().find(|u| u.key == key) else {
                self.unresolved(key_text, &file.path, site());
                continue;
            };
            if unit.text != translation.source {
                self.applied.stale.push(StaleUnit {
                    key: key_text.clone(),
                    text: unit.text.clone(),
                    translated_from: translation.source.clone(),
                });
                self.findings.push(
                    Diagnostic::new(
                        Code::TranslationStale,
                        format!(
                            "{key_text}: translated from {:?}, and the source now reads {:?}",
                            translation.source, unit.text
                        ),
                    )
                    .at(Some(site()))
                    .actual(unit.text.clone()),
                );
            }
            match translate_unit(
                index,
                &module.source,
                unit,
                &translation.text,
                lang,
                self.applied.product.run_binding,
            ) {
                Ok(t) => {
                    let pending = Pending {
                        range: unit.children.clone(),
                        text: t.children,
                        anchors: t.anchors,
                        wraps: t.wraps,
                        key: key_text.clone(),
                        file: file.path.clone(),
                        framed: None,
                    };
                    self.translated.insert(key_text.clone());
                    self.pending
                        .entry(key.module.clone())
                        .or_default()
                        .insert(key_text.clone(), pending);
                }
                Err(e) => self.findings.push(
                    Diagnostic::new(Code::VariantInvalid, format!("{key_text}: {}", e.0))
                        .at(Some(site())),
                ),
            }
        }
    }

    /// `translation-missing` at every paragraph of the document's modules no translation reached.
    fn missing(&mut self) {
        let modules: Vec<String> = self
            .files
            .paths()
            .filter(|p| is_module(p))
            .map(str::to_string)
            .collect();
        for path in modules {
            let Some(module) =
                self.cache
                    .module(self.files, &path, (self.applied.product.author)())
            else {
                continue;
            };
            for unit in &module.units {
                let key = unit.key.to_string();
                if self.translated.contains(&key) {
                    continue;
                }
                let (line, column) = position(&module.source, unit.children.start);
                let (end_line, end_column) = position(&module.source, unit.children.end);
                self.findings.push(
                    Diagnostic::new(
                        Code::TranslationMissing,
                        format!("{key}: no translation; the paragraph is built in its source text"),
                    )
                    .at(Some(Source {
                        file: path.clone(),
                        line,
                        column,
                        end_line,
                        end_column,
                    }))
                    .actual(unit.text.clone()),
                );
                self.applied.missing.push(UnitText {
                    key,
                    text: unit.text.clone(),
                });
            }
        }
    }

    /// The copy of every module a replacement reaches; replacements whose ranges overlap (a
    /// value inside a translated paragraph) are refused.
    fn copies(&mut self) {
        let pending = std::mem::take(&mut self.pending);
        for (module, entries) in pending {
            let Some(keys) =
                self.cache
                    .module(self.files, &module, (self.applied.product.author)())
            else {
                continue;
            };
            let source = Arc::clone(&keys.source);
            let mut kept: Vec<Pending> = Vec::new();
            let mut entries: Vec<Pending> = entries.into_values().collect();
            entries.sort_by_key(|p| (p.range.start, p.range.end));
            for p in entries {
                if let Some(q) = kept
                    .iter()
                    .find(|q| q.range.start < p.range.end && p.range.start < q.range.end)
                {
                    let message = format!(
                        "{} and {} replace overlapping text of {module}",
                        q.key, p.key
                    );
                    self.findings.push(
                        Diagnostic::new(Code::VariantInvalid, message)
                            .at(Some(file_start(&p.file))),
                    );
                    continue;
                }
                kept.push(p);
            }
            let appended = if kept.iter().any(|p| p.wraps) {
                format!(
                    "\nimport {{ {} as {} }} from \"{}\";\n",
                    self.applied.product.run_component,
                    self.applied.product.run_binding,
                    self.applied.product.run_source
                )
            } else {
                String::new()
            };
            for p in &kept {
                if let Some(start) = p.framed {
                    let (line, column) = position(&source, start);
                    self.applied.framed.insert((module.clone(), line, column));
                }
            }
            self.applied.overrides.insert(
                module.clone(),
                kept.iter()
                    .map(|p| Override {
                        key: p.key.clone(),
                        file: p.file.clone(),
                        range: p.range.clone(),
                    })
                    .collect(),
            );
            let replacements = kept
                .into_iter()
                .map(|p| (p.range, p.text, p.anchors))
                .collect();
            self.applied
                .overlays
                .maps
                .insert(module, OverlayMap::new(&source, replacements, &appended));
        }
    }
}

fn unresolved(key: &str, file: &str, site: Source) -> Diagnostic {
    Diagnostic::new(
        Code::OverrideUnresolved,
        format!("{key}: {file} names a literal the source no longer holds"),
    )
    .at(Some(site))
}

impl<S: PageSetting + 'static> Overlaid for Applied<S> {
    fn findings(&self) -> &[Diagnostic] {
        &self.findings
    }

    fn is_empty(&self) -> bool {
        self.overlays.is_empty()
    }

    fn files<'a>(&'a self, base: &'a dyn DocumentFiles) -> Box<dyn DocumentFiles + 'a> {
        Box::new(OverlayFiles {
            base,
            overlays: &self.overlays,
        })
    }

    fn script_error(&self, error: DocError) -> DocError {
        Applied::script_error(self, error)
    }

    fn data_report(&self, report: DataReport) -> DataReport {
        Applied::data_report(self, report)
    }

    fn finish(
        self: Box<Self>,
        evaluated: Evaluated,
        selection: &VariantSelection,
        holds: bool,
    ) -> (Evaluated, Vec<Diagnostic>) {
        let selected = (*self).finish_holding(evaluated, selection, holds);
        (selected.evaluated, selected.findings)
    }
}
