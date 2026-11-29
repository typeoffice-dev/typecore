//! The components a product registers, as the shared catalog queries read them
//! ([`ComponentCatalog`]): what each is called and for, its detail card, and what it takes as
//! its children.

use serde_json::{Map, Value};

use crate::queries::Accepted;

/// One registered component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentEntry {
    pub name: String,
    /// Its tier's name.
    pub tier: &'static str,
    /// Whether its tier is the one documents are written in.
    pub authoring: bool,
    pub category: &'static str,
    /// Its one-line summary.
    pub summary: String,
    /// When to use it, where its record says.
    pub use_when: Option<&'static str>,
    /// Whether its tag is another component's alias, which that component answers for.
    pub alias: bool,
    /// Its library contract's words, where it calls one.
    pub contract: Option<ContractEntry>,
}

/// What a component's library contract adds to finding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractEntry {
    /// The contract's search words.
    pub keywords: Vec<&'static str>,
    /// Its gallery category's name.
    pub gallery: &'static str,
    /// The names of the relations its drawing shows.
    pub relations: Vec<&'static str>,
}

/// The components of a product's registry, as the shared queries read them.
pub trait ComponentCatalog {
    /// Every registered component.
    fn components(&self) -> Vec<ComponentEntry>;
    /// The detail card of the component `name`, as the catalog holds it.
    fn card(&self, name: &str) -> Option<Value>;
    /// The entries the card of `name` folds, by prop name; none where it folds none.
    fn card_details(&self, name: &str) -> Map<String, Value>;
    /// The most characters a page of a card takes, as compact JSON.
    fn card_chars(&self) -> usize;
    /// What the component `name` takes as its children, every rule resolved; none for a name
    /// not registered.
    fn children(&self, name: &str) -> Option<Accepted>;
}
