//! Document variants: the axes a document's variants are chosen on, the language and audience
//! options, a variant file's values and translations, the selection a build is given, and the
//! `Variant`s the selection keeps or drops in the evaluated tree.
//!
//! The selection reaches the tree after evaluation, never the evaluation itself, so the tree a
//! document evaluates to is the same in every variant. [`resolve`] keeps the children of each
//! `Variant` whose `only` and `except` the selection meets, in its place among its parent's
//! children, and drops the others; what a size option does to the tree is the product's. The
//! JSON schema of a variant file, `catalog/variant.schema.json`, is generated from these types.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::node::{Child, Node, Prop};

/// An option of the `size` axis: the product's page setting, by its id and label. What a
/// selection of it does to the evaluated tree is the product's.
pub trait PageSetting:
    fmt::Debug + Clone + PartialEq + Serialize + DeserializeOwned + JsonSchema
{
    fn id(&self) -> &str;
    /// The option's name, as an exported file and a picker show it.
    fn label(&self) -> &str;
    /// Why the setting does not read, where it does not.
    fn problem(&self) -> Option<String>;
}

/// The configuration's `variants`: each axis's options. An axis with none is only its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    bound = "S: PageSetting"
)]
#[schemars(rename = "VariantSettings")]
pub struct VariantSettings<S: PageSetting> {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub size: Vec<S>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub language: Vec<LanguageOption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audience: Vec<AudienceOption>,
}

impl<S: PageSetting> Default for VariantSettings<S> {
    fn default() -> Self {
        VariantSettings {
            size: Vec::new(),
            language: Vec::new(),
            audience: Vec::new(),
        }
    }
}

impl<S: PageSetting> VariantSettings<S> {
    /// The ids and labels of an axis's options, in the order written.
    pub fn options(&self, axis: Axis) -> Vec<(&str, &str)> {
        match axis {
            Axis::Size => self.size.iter().map(|o| (o.id(), o.label())).collect(),
            Axis::Language => self
                .language
                .iter()
                .map(|o| (o.id.as_str(), o.label.as_str()))
                .collect(),
            Axis::Audience => self
                .audience
                .iter()
                .map(|o| (o.id.as_str(), o.label.as_str()))
                .collect(),
        }
    }

    /// Whether the axis has an option `id`.
    pub fn has(&self, axis: Axis, id: &str) -> bool {
        self.options(axis).iter().any(|(i, _)| *i == id)
    }

    pub fn size(&self, id: &str) -> Option<&S> {
        self.size.iter().find(|o| o.id() == id)
    }

    pub fn language(&self, id: &str) -> Option<&LanguageOption> {
        self.language.iter().find(|o| o.id == id)
    }

    /// Each axis's options by id and label, as a picker and a selection read them.
    pub fn choices(&self) -> VariantChoices {
        let of = |axis| {
            self.options(axis)
                .into_iter()
                .map(|(id, label)| (id.to_string(), label.to_string()))
                .collect()
        };
        VariantChoices {
            size: of(Axis::Size),
            language: of(Axis::Language),
            audience: of(Axis::Audience),
        }
    }
}

/// Each axis's options by id and label: what a picker shows and a selection is checked
/// against, whatever a product's page setting holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariantChoices {
    size: Vec<(String, String)>,
    language: Vec<(String, String)>,
    audience: Vec<(String, String)>,
}

impl VariantChoices {
    /// The ids and labels of an axis's options, in the order written.
    pub fn options(&self, axis: Axis) -> Vec<(&str, &str)> {
        let options = match axis {
            Axis::Size => &self.size,
            Axis::Language => &self.language,
            Axis::Audience => &self.audience,
        };
        options
            .iter()
            .map(|(id, label)| (id.as_str(), label.as_str()))
            .collect()
    }

    /// Whether the axis has an option `id`.
    pub fn has(&self, axis: Axis, id: &str) -> bool {
        self.options(axis).iter().any(|(i, _)| *i == id)
    }

    /// Every selection: each axis's default and each of its options, the default of every
    /// axis first, then by axis order and option order.
    pub fn combinations(&self) -> Vec<VariantSelection> {
        let mut out = vec![VariantSelection::default()];
        for axis in Axis::ALL {
            let ids: Vec<&str> = self.options(axis).into_iter().map(|(i, _)| i).collect();
            let mut next = Vec::new();
            for s in &out {
                next.push(s.clone());
                for id in &ids {
                    let mut chosen = s.clone();
                    chosen.set(axis, Some((*id).to_string()));
                    next.push(chosen);
                }
            }
            out = next;
        }
        out
    }
}

/// What a selection does to an evaluated tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Selected<S> {
    pub selection: VariantSelection,
    /// The size option chosen; none at the size axis's default.
    pub size: Option<S>,
    /// The elements whose frame a value of the size option wrote, by where they were
    /// written: their frames are left as the option states them.
    pub framed: BTreeSet<(String, u32, u32)>,
}

impl<S> Default for Selected<S> {
    fn default() -> Self {
        Selected {
            selection: VariantSelection::default(),
            size: None,
            framed: BTreeSet::new(),
        }
    }
}

/// The component that keeps or drops its children by the selection.
pub const VARIANT: &str = "Variant";

/// A variant axis, in the order values that two axes give one key are applied: the later
/// axis's value is the one used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    Size,
    Language,
    Audience,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::Size, Axis::Language, Axis::Audience];

    pub fn as_str(self) -> &'static str {
        match self {
            Axis::Size => "size",
            Axis::Language => "language",
            Axis::Audience => "audience",
        }
    }

    pub fn parse(name: &str) -> Option<Axis> {
        Axis::ALL.into_iter().find(|a| a.as_str() == name)
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One option of the `language` axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LanguageOption {
    pub id: String,
    pub label: String,
    /// The language tag a translated run that states none takes (`en-US`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

/// One option of the `audience` axis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudienceOption {
    pub id: String,
    pub label: String,
}

/// What a build is given: one option id per axis, or the axis's default.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct VariantSelection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
}

impl VariantSelection {
    /// The option chosen on `axis`; none for its default.
    pub fn get(&self, axis: Axis) -> Option<&str> {
        match axis {
            Axis::Size => self.size.as_deref(),
            Axis::Language => self.language.as_deref(),
            Axis::Audience => self.audience.as_deref(),
        }
    }

    pub fn set(&mut self, axis: Axis, id: Option<String>) {
        match axis {
            Axis::Size => self.size = id,
            Axis::Language => self.language = id,
            Axis::Audience => self.audience = id,
        }
    }

    /// Whether every axis is at its default.
    pub fn is_default(&self) -> bool {
        Axis::ALL.into_iter().all(|a| self.get(a).is_none())
    }

    /// The options chosen, by axis order.
    pub fn chosen(&self) -> Vec<(Axis, &str)> {
        Axis::ALL
            .into_iter()
            .filter_map(|a| Some((a, self.get(a)?)))
            .collect()
    }

    /// A selection written as `size=a4,language=en`; an empty text is every default.
    pub fn parse(text: &str) -> Result<VariantSelection, String> {
        let mut out = VariantSelection::default();
        for pair in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (axis, id) = pair
                .split_once('=')
                .ok_or_else(|| format!("{pair:?} is not `<axis>=<option>`"))?;
            let axis = Axis::parse(axis.trim()).ok_or_else(|| {
                format!("{axis:?} is not a variant axis: size, language or audience")
            })?;
            if out.get(axis).is_some() {
                return Err(format!("the axis {axis} is chosen twice"));
            }
            out.set(axis, Some(id.trim().to_string()));
        }
        Ok(out)
    }
}

impl fmt::Display for VariantSelection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (axis, id)) in self.chosen().into_iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            write!(f, "{axis}={id}")?;
        }
        Ok(())
    }
}

/// A variant file, `variants/<axis>/<id>.json`: the literal values and the translations that
/// differ in that option, by provenance key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VariantFile {
    /// Each key's value: a JSON value of the kind of the literal it replaces.
    #[serde(default)]
    pub values: BTreeMap<String, serde_json::Value>,
    /// Each paragraph's translation, by its `$text` key.
    #[serde(default)]
    pub texts: BTreeMap<String, Translation>,
}

/// One paragraph's translation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Translation {
    /// The paragraph's text when it was translated.
    pub source: String,
    /// The translation: runs as `<n>…</n>` and expressions as `{expression}`, as `source`
    /// writes them.
    pub text: String,
}

/// The document path of a variant file.
pub fn variant_path(axis: Axis, id: &str) -> String {
    format!("variants/{axis}/{id}.json")
}

/// Whether a document path is under `variants/`.
pub fn is_variant_path(path: &str) -> bool {
    path.starts_with("variants/")
}

/// `catalog/variant.schema.json`.
pub fn variant_schema() -> String {
    let schema = schemars::schema_for!(VariantFile);
    format!("{:#}\n", schema.as_value())
}

/// Whether a `Variant` stands anywhere under `node`.
pub fn holds_variant(node: &Node) -> bool {
    node.children.iter().any(|c| match c {
        Child::Node(n) => n.component == VARIANT || holds_variant(n),
        Child::Text(_) => false,
    })
}

/// Whether a `Variant`'s `only` and `except` meet the selection: every axis `only` names is at
/// one of the options it lists, and no axis `except` names is at one of its options. An axis at
/// its default meets no option.
pub fn meets(variant: &Node, selection: &VariantSelection) -> bool {
    let lists = |prop: &str| -> Vec<(Axis, Vec<String>)> {
        let Some(Prop::Object(axes)) = variant.props.get(prop) else {
            return Vec::new();
        };
        axes.iter()
            .filter_map(|(axis, ids)| {
                let axis = Axis::parse(axis)?;
                let ids = match ids {
                    Prop::List(l) => l
                        .iter()
                        .filter_map(|p| match p {
                            Prop::String(s) => Some(s.clone()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                Some((axis, ids))
            })
            .collect()
    };
    let at = |axis: Axis, ids: &[String]| {
        selection
            .get(axis)
            .is_some_and(|chosen| ids.iter().any(|i| i == chosen))
    };
    lists("only").iter().all(|(axis, ids)| at(*axis, ids))
        && !lists("except").iter().any(|(axis, ids)| at(*axis, ids))
}

/// `node` with every `Variant` under it resolved: each replaced by its children where its
/// `only` and `except` meet the selection ([`meets`]) and left out where they do not.
#[must_use]
pub fn resolve(mut node: Node, selection: &VariantSelection) -> Node {
    let children = std::mem::take(&mut node.children);
    let mut kept = Vec::with_capacity(children.len());
    for child in children {
        splice(child, selection, &mut kept);
    }
    node.children = kept.into();
    node
}

/// Puts `child` into `out`, a `Variant` as its children or as nothing.
fn splice(child: Child, selection: &VariantSelection, out: &mut Vec<Child>) {
    match child {
        Child::Node(n) if n.component == VARIANT => {
            if meets(&n, selection) {
                for c in n.into_inner().children {
                    splice(c, selection, out);
                }
            }
        }
        Child::Node(n) => out.push(Child::from(resolve(n.into_inner(), selection))),
        text => out.push(text),
    }
}

#[cfg(test)]
mod tests;
