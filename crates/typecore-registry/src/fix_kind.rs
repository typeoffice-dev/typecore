//! What a fix does: its kind, one of a closed list as diagnostic codes are, and the values the
//! kind's text names. A kind travels as its kebab-case identifier; its text in each language the
//! builder provides text in is a resource (`fix-<kind>` in the catalog the kind names), filled
//! with the fix's values. The record keeps the English text as the fix's `title`, made from the
//! same resource, so the record reads alone; a reader that shows a fix in another language makes
//! the text from the kind and the values ([`crate::Fix::title_in`]).
//!
//! The kinds the shared mechanisms make are [`CORE_FIX_KINDS`], their text this crate's
//! `strings/<tag>/fixes.ftl`; a product lists its own kinds with its own catalog.

use std::borrow::Cow;
use std::fmt;
use std::ptr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use typecore_model::language::{Catalog, Language};

/// The kind of a fix: its identifier and the catalog that holds its text.
#[derive(Clone, Copy)]
pub struct FixKind {
    id: &'static str,
    catalog: fn() -> &'static Catalog,
}

impl FixKind {
    /// The kind `id`, its text the message `fix-<id>` of `catalog`.
    #[must_use]
    pub const fn new(id: &'static str, catalog: fn() -> &'static Catalog) -> Self {
        FixKind { id, catalog }
    }

    /// The kind's kebab-case identifier.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.id
    }

    /// The key of the kind's message.
    #[must_use]
    pub fn key(self) -> String {
        format!("fix-{}", self.id)
    }

    /// The catalog that holds the kind's text.
    #[must_use]
    pub fn catalog(self) -> &'static Catalog {
        (self.catalog)()
    }

    /// The kind's text in `language` with `values` in its placeables ([`Catalog::say`]).
    #[must_use]
    pub fn text(self, language: Language, values: &[(&str, &str)]) -> String {
        self.catalog().say(language, &self.key(), values)
    }
}

impl PartialEq for FixKind {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for FixKind {}

impl fmt::Debug for FixKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id)
    }
}

impl fmt::Display for FixKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id)
    }
}

impl Serialize for FixKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id)
    }
}

impl JsonSchema for FixKind {
    fn schema_name() -> Cow<'static, str> {
        "FixKind".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "What the fix does, as a kebab-case identifier from the closed list of \
                            fix kinds (the shared kinds and the product's)."
        })
    }
}

static FIXES: Catalog = Catalog::new(
    &[include_str!("../strings/en/fixes.ftl")],
    &[include_str!("../strings/ko/fixes.ftl")],
);

fn fixes() -> &'static Catalog {
    &FIXES
}

impl FixKind {
    /// A prop written by a name it does not have, renamed (`prop`, `name`).
    pub const RENAME_PROP: FixKind = FixKind::new("rename-prop", fixes);
    /// A bare number written with its unit (`value`, `text`).
    pub const WRITE_WITH_UNIT: FixKind = FixKind::new("write-with-unit", fixes);
    /// A value out of its range taken to the nearest bound (`prop`, `bound`).
    pub const CLAMP_VALUE: FixKind = FixKind::new("clamp-value", fixes);
    /// A prop that states the value it inherits, removed (`prop`).
    pub const REMOVE_INHERITED: FixKind = FixKind::new("remove-inherited", fixes);
    /// A colour written as the theme colour of the same value, by the theme's name (`slot`).
    pub const NAME_THEME_COLOR: FixKind = FixKind::new("name-theme-color", fixes);
    /// A design the document lacks replaced by the default design (`design`).
    pub const USE_DEFAULT_DESIGN: FixKind = FixKind::new("use-default-design", fixes);
    /// A value replaced by the one wanted (`wanted`, `actual`).
    pub const REPLACE_VALUE: FixKind = FixKind::new("replace-value", fixes);
    /// A package imported by an earlier name, imported by its name.
    pub const IMPORT_BY_NAME: FixKind = FixKind::new("import-by-name", fixes);
    /// An element its parent does not take, wrapped in one that it does (`wrapper`).
    pub const WRAP_IN: FixKind = FixKind::new("wrap-in", fixes);
    /// A data reference that names nothing, made to name a near one (`choice`).
    pub const READ_INSTEAD: FixKind = FixKind::new("read-instead", fixes);
    /// A column a data file lacks, replaced by a near one (`column`).
    pub const READ_COLUMN: FixKind = FixKind::new("read-column", fixes);
    /// A data file read with the encoding it is written in (`path`, `encoding`).
    pub const READ_AS_ENCODING: FixKind = FixKind::new("read-as-encoding", fixes);
}

/// The fix kinds the shared mechanisms make, whatever the product.
pub const CORE_FIX_KINDS: &[FixKind] = &[
    FixKind::RENAME_PROP,
    FixKind::WRITE_WITH_UNIT,
    FixKind::CLAMP_VALUE,
    FixKind::REMOVE_INHERITED,
    FixKind::NAME_THEME_COLOR,
    FixKind::USE_DEFAULT_DESIGN,
    FixKind::REPLACE_VALUE,
    FixKind::IMPORT_BY_NAME,
    FixKind::WRAP_IN,
    FixKind::READ_INSTEAD,
    FixKind::READ_COLUMN,
    FixKind::READ_AS_ENCODING,
];

/// The problems of `kinds`: a kind whose catalog lacks its message in a language, an identifier
/// two kinds share, the problems of the kinds' catalogs ([`Catalog::problems`]), and a message of
/// a catalog no kind names. Every producer of kinds runs this over its list in a test.
#[must_use]
pub fn kind_problems(kinds: &[FixKind]) -> Vec<String> {
    let mut problems = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        if kinds[..i].contains(kind) {
            problems.push(format!("{kind}: listed twice"));
        }
        let key = kind.key();
        for language in Language::ALL {
            if kind.catalog().text(language, &key).is_none() {
                problems.push(format!("{kind}: no {key} in {}", language.tag()));
            }
        }
    }
    let mut catalogs: Vec<&'static Catalog> = Vec::new();
    for kind in kinds {
        if !catalogs.iter().any(|c| ptr::eq(*c, kind.catalog())) {
            catalogs.push(kind.catalog());
        }
    }
    for catalog in catalogs {
        problems.extend(catalog.problems());
        for language in Language::ALL {
            for key in catalog.keys(language) {
                let named = key
                    .strip_prefix("fix-")
                    .is_some_and(|id| kinds.iter().any(|k| k.as_str() == id));
                if !named {
                    problems.push(format!("{key} in {}: no kind", language.tag()));
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shared_fix_kind_has_its_text_in_every_language() {
        assert_eq!(kind_problems(CORE_FIX_KINDS), Vec::<String>::new());
    }

    #[test]
    fn a_kind_fills_its_text_with_the_values_it_names() {
        let values = [("prop", "colour"), ("name", "color")];
        assert_eq!(
            FixKind::RENAME_PROP.text(Language::English, &values),
            "rename colour to color"
        );
        assert_eq!(
            FixKind::RENAME_PROP.text(Language::Korean, &values),
            "속성 이름 바꾸기: colour → color"
        );
    }
}
