//! `search_components`, `get_component` and `allowed_children`: the components of a
//! product's registry ([`ComponentCatalog`]) found by what they are for, their detail cards,
//! and what each takes as its children (`docs/design/agent-authoring.md`, authoring guide,
//! catalog).

use std::collections::BTreeSet;
use std::mem;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};
use typecore_doc::Files;
use typecore_registry::catalog::{ComponentCatalog, ComponentEntry};
use typecore_registry::diagnostic::nearest;

use crate::QueryError;

/// A text's words, lower-cased: runs of letters and digits, a name split where its case
/// turns (`ListItem` is `list` and `item`).
pub fn words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut word = String::new();
    let mut previous_lower = false;
    for c in text.chars() {
        if !c.is_alphanumeric() {
            if !word.is_empty() {
                out.insert(mem::take(&mut word));
            }
            previous_lower = false;
            continue;
        }
        if c.is_uppercase() && previous_lower && !word.is_empty() {
            out.insert(mem::take(&mut word));
        }
        previous_lower = c.is_lowercase() || c.is_ascii_digit();
        word.extend(c.to_lowercase());
    }
    if !word.is_empty() {
        out.insert(word);
    }
    out
}

/// Whether two words are forms of one: they share their first four letters at least, and
/// all but the last two letters of the shorter (`chart` and `charts`, `compare` and
/// `comparison`).
pub fn same_stem(a: &str, b: &str) -> bool {
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let shorter = a.chars().count().min(b.chars().count());
    common >= 4 && common + 2 >= shorter
}

/// How well a field's words answer a query word: 2 for the word itself, 1 for another
/// form of it ([`same_stem`]), 0 otherwise.
pub fn matches(query: &str, field: &BTreeSet<String>) -> u32 {
    if field.contains(query) {
        return 2;
    }
    u32::from(field.iter().any(|w| same_stem(query, w)))
}

/// The score of fields weighted `(weight, words)` against a query: every query word's
/// best match, weighted by the field it was found in.
pub fn score(query: &BTreeSet<String>, fields: &[(u32, BTreeSet<String>)]) -> u32 {
    query
        .iter()
        .map(|q| {
            fields
                .iter()
                .map(|(weight, field)| weight * matches(q, field))
                .max()
                .unwrap_or(0)
        })
        .sum()
}

/// A component a search found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ComponentHit {
    pub name: String,
    pub tier: String,
    pub category: String,
    pub summary: String,
    /// The gallery category of a library contract's component.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gallery: Option<String>,
    /// When to use it, where its record says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub use_when: Option<String>,
    /// How well it answers the query; higher is better.
    pub score: u32,
}

/// What a component is found by, weighted: its name (most), its summary and a contract's
/// search words, its use, its category, and a contract's gallery category and relations
/// (least).
fn component_fields(m: &ComponentEntry) -> Vec<(u32, BTreeSet<String>)> {
    let mut fields = vec![
        (3, words(&m.name)),
        (2, words(&m.summary)),
        (1, m.use_when.map(words).unwrap_or_default()),
        (1, words(m.category)),
    ];
    if let Some(contract) = &m.contract {
        fields.push((2, words(&contract.keywords.join(" "))));
        fields.push((
            1,
            words(&format!(
                "{} {}",
                contract.gallery,
                contract.relations.join(" ")
            )),
        ));
    }
    fields
}

/// The components that answer `query` best, best first, at most `limit` of them: the
/// authoring tier, or every tier where `all_tiers` is set, without the alias tags, whose
/// components answer for them; only the components that draw `relation`, where it is given.
/// A component scores for every query word found in its name (most), its summary or search
/// words, its use or its category (least).
pub fn search_components(
    catalog: &dyn ComponentCatalog,
    query: &str,
    relation: Option<&str>,
    all_tiers: bool,
    limit: usize,
) -> Vec<ComponentHit> {
    let query = words(query);
    let mut hits: Vec<ComponentHit> = catalog
        .components()
        .iter()
        .filter(|m| all_tiers || m.authoring)
        .filter(|m| !m.alias)
        .filter(|m| {
            relation.is_none_or(|r| {
                m.contract
                    .as_ref()
                    .is_some_and(|c| c.relations.contains(&r))
            })
        })
        .filter_map(|m| {
            // With a relation and no words, every component that draws it answers.
            let score = match score(&query, &component_fields(m)) {
                0 if query.is_empty() && relation.is_some() => 1,
                s => s,
            };
            (score > 0).then(|| ComponentHit {
                name: m.name.clone(),
                tier: m.tier.to_string(),
                category: m.category.to_string(),
                summary: m.summary.clone(),
                gallery: m.contract.as_ref().map(|c| c.gallery.to_string()),
                use_when: m.use_when.map(str::to_string),
                score,
            })
        })
        .collect();
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    hits.truncate(limit);
    hits
}

/// One page of a component's card: the card itself first, then the entries it folds.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CardPage {
    pub component: String,
    /// The page, from 1.
    pub page: usize,
    pub pages: usize,
    /// Page 1: the card as `catalog/cards.json` holds it. A later page: folded prop
    /// entries by prop name, as `catalog/card-details.json` holds them, in name order.
    pub content: Value,
}

fn chars(value: &Value) -> usize {
    value.to_string().chars().count()
}

/// The pages of `card` and its folded `details`: the card, then the entries in prop-name
/// order, each page holding as many as stay within `limit` characters. An entry longer than
/// that on its own takes a page by itself. An entry that is a list (the design list) is dealt
/// item by item under its own name, in its own order.
fn card_pages(card: Value, details: Map<String, Value>, limit: usize) -> Vec<Value> {
    let mut entries: Vec<(String, Value)> = details.into_iter().collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut pages = vec![card];
    let mut page = Map::new();
    let mut place =
        |page: &mut Map<String, Value>, with: Map<String, Value>, name: &str, entry: Value| {
            if !page.is_empty() && chars(&Value::Object(with.clone())) > limit {
                pages.push(Value::Object(mem::take(page)));
                page.insert(name.to_string(), entry);
            } else {
                *page = with;
            }
        };
    for (name, entry) in entries {
        let Value::Array(items) = entry else {
            let mut with = page.clone();
            with.insert(name.clone(), entry.clone());
            place(&mut page, with, &name, entry);
            continue;
        };
        for item in items {
            let mut list = match page.get(&name) {
                Some(Value::Array(held)) => held.clone(),
                _ => Vec::new(),
            };
            list.push(item.clone());
            let mut with = page.clone();
            with.insert(name.clone(), Value::Array(list));
            place(&mut page, with, &name, Value::Array(vec![item]));
        }
    }
    if !page.is_empty() {
        pages.push(Value::Object(page));
    }
    pages
}

/// Page `page` (from 1) of the detail card of `component`.
pub fn get_component(
    catalog: &dyn ComponentCatalog,
    component: &str,
    page: usize,
) -> Result<CardPage, QueryError> {
    let card = catalog.card(component).ok_or_else(|| {
        let names = catalog.components();
        QueryError::unknown_component(names.iter().map(|m| m.name.as_str()), component)
    })?;
    let mut pages = card_pages(card, catalog.card_details(component), catalog.card_chars());
    let count = pages.len();
    if page == 0 || page > count {
        return Err(QueryError::NoPage { page, pages: count });
    }
    Ok(CardPage {
        component: component.to_string(),
        page,
        pages: count,
        content: pages.swap_remove(page - 1),
    })
}

/// The files a product's catalog ships, by the path a card, a search hit or the authoring
/// guide names them with, and the files of a new document.
pub trait CatalogFiles {
    /// Every catalog file with its bytes, sorted by path.
    fn files(&self) -> &'static [(&'static str, &'static [u8])];
    /// The package names a path may be written with before it.
    fn packages(&self) -> &'static [&'static str];
    /// The files of a new document, `language` (a BCP 47 tag) the language it declares for
    /// its text where given.
    ///
    /// # Errors
    ///
    /// What reading the catalog files the new document copies refuses.
    fn new_document(&self, language: Option<&str>) -> Result<Files, QueryError>;
}

/// The path of every catalog file of `catalog`, sorted.
pub fn catalog_paths(catalog: &dyn CatalogFiles) -> Vec<&'static str> {
    catalog.files().iter().map(|(path, _)| *path).collect()
}

/// The catalog file of `catalog` at `path`, with or without one of its package names before
/// it: its path in the package and its bytes.
///
/// # Errors
///
/// [`QueryError::UnknownFile`] for a path no catalog file has, with the nearest paths.
pub fn catalog_file(
    catalog: &dyn CatalogFiles,
    path: &str,
) -> Result<(&'static str, &'static [u8]), QueryError> {
    let path = catalog.packages().iter().fold(path, |path, package| {
        path.trim_start_matches(format!("{package}/").as_str())
    });
    let files = catalog.files();
    files
        .binary_search_by(|(p, _)| p.cmp(&path))
        .map(|i| files[i])
        .map_err(|_| QueryError::UnknownFile {
            path: path.to_string(),
            nearest: nearest(path, catalog_paths(catalog), 3),
        })
}

/// Whether `tag` reads as a BCP 47 language tag: a primary subtag of two or three letters, then
/// subtags of one to eight letters or digits, joined by hyphens (`ko`, `ko-KR`, `zh-Hant-TW`).
pub fn is_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let primary = parts.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && primary.chars().all(|c| c.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The files of a new document of `catalog`, declaring `language` where given.
///
/// # Errors
///
/// [`QueryError::LanguageTag`] for a `language` that is no language tag; what the product's
/// template refuses.
pub fn new_document(
    catalog: &dyn CatalogFiles,
    language: Option<&str>,
) -> Result<Files, QueryError> {
    if let Some(tag) = language
        && !is_language_tag(tag)
    {
        return Err(QueryError::LanguageTag {
            tag: tag.to_string(),
        });
    }
    catalog.new_document(language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The page size the tests deal cards into.
    const LIMIT: usize = 2100;

    #[test]
    fn forms_of_one_word_match_and_words_that_only_begin_alike_do_not() {
        assert!(same_stem("chart", "charts"));
        assert!(same_stem("compare", "comparison"));
        assert!(!same_stem("table", "tabs"));
    }

    #[test]
    fn a_name_splits_where_its_case_turns() {
        let w: Vec<String> = words("PageNumber, two-column ListItem")
            .into_iter()
            .collect();
        assert_eq!(w, ["column", "item", "list", "number", "page", "two"]);
    }

    /// Folded entries shaped as `catalog/card-details.json` holds a choice's variants:
    /// every one reachable, in name order, and no page over the limit.
    #[test]
    fn folded_entries_are_dealt_into_pages_within_the_limit() {
        let mut details = Map::new();
        for i in 0..41 {
            details.insert(
                format!("variant{i:02}"),
                json!({ "type": format!("AlternateVariant{i}Props<U>"), "xml": format!("a:v{i}") }),
            );
        }
        let card = json!({ "name": "AlternateChoice", "props": { "choices": { "choice": 41 } } });
        let pages = card_pages(card.clone(), details.clone(), LIMIT);
        assert_eq!(pages[0], card);
        assert!(pages.len() > 2, "{} pages", pages.len());
        let mut seen = Vec::new();
        for page in &pages[1..] {
            assert!(chars(page) <= LIMIT, "{}", chars(page));
            seen.extend(page.as_object().expect("entries").keys().cloned());
        }
        let want: Vec<String> = details.keys().cloned().collect();
        assert_eq!(seen, want);
        // An entry over the limit on its own takes a page by itself.
        let mut long = Map::new();
        long.insert("a".into(), json!("x".repeat(LIMIT)));
        long.insert("b".into(), json!("y"));
        assert_eq!(card_pages(json!({}), long, LIMIT).len(), 3);
    }

    /// A design list past the limit is dealt item by item, in its own order, and every page
    /// stays within the limit.
    #[test]
    fn a_design_list_past_the_limit_is_dealt_into_pages_in_order() {
        let designs: Vec<Value> = (0..150)
            .map(|i| json!({ "id": format!("design{i:02}"), "renders": ["title", "description"] }))
            .collect();
        let mut details = Map::new();
        details.insert("designs".into(), Value::Array(designs.clone()));
        details.insert(
            "contract".into(),
            json!({ "gallery": "text", "roles": { "title": "text" } }),
        );
        let card = json!({ "name": "Big" });
        let pages = card_pages(card.clone(), details, LIMIT);
        assert_eq!(pages[0], card);
        assert!(pages.len() > 3, "{} pages", pages.len());
        let mut seen = Vec::new();
        for page in &pages[1..] {
            assert!(chars(page) <= LIMIT, "{}", chars(page));
            if let Some(Value::Array(items)) = page.get("designs") {
                seen.extend(items.iter().cloned());
            }
        }
        assert_eq!(seen, designs);
        assert_eq!(pages[1]["contract"]["gallery"], "text");
    }
}
