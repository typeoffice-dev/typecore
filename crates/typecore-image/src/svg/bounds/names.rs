//! Which element a reference of an SVG document leads to, found as `usvg` finds it.
//!
//! An id may be given twice, and drawing programs write such files. `usvg` reads a `use` and a
//! `tref` on the XML document and takes the first element of the id there; every other reference
//! it follows in the tree it made, where the last one of the id counts.

use std::collections::HashMap;

use roxmltree::{Document, Node};
use svgtypes::{FilterValue, FilterValueListParser, FuncIRI, IRI, Paint};

const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// The elements `usvg` keeps wherever they stand outside a text, beside `text` and `use`.
const ELEMENTS: [&str; 50] = [
    "a",
    "circle",
    "clipPath",
    "defs",
    "ellipse",
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feConvolveMatrix",
    "feDiffuseLighting",
    "feDisplacementMap",
    "feDistantLight",
    "feDropShadow",
    "feFlood",
    "feFuncA",
    "feFuncB",
    "feFuncG",
    "feFuncR",
    "feGaussianBlur",
    "feImage",
    "feMerge",
    "feMergeNode",
    "feMorphology",
    "feOffset",
    "fePointLight",
    "feSpecularLighting",
    "feSpotLight",
    "feTile",
    "feTurbulence",
    "filter",
    "g",
    "image",
    "line",
    "linearGradient",
    "marker",
    "mask",
    "path",
    "pattern",
    "polygon",
    "polyline",
    "radialGradient",
    "rect",
    "stop",
    "svg",
    "switch",
    "symbol",
    "textPath",
    "tref",
    "tspan",
];

/// The element a reference takes where several have its id.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Takes {
    /// The first of the XML document.
    First,
    /// The last of those `usvg` keeps.
    Last,
}

/// What `usvg` keeps of the elements inside one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keeps {
    Nothing,
    Elements,
    /// The runs of a text.
    Runs,
}

impl Keeps {
    /// What is kept inside `node`, `None` when `node` is left out itself.
    fn inside(self, node: Node<'_, '_>) -> Option<Self> {
        if !node.is_element() || !matches!(node.tag_name().namespace(), None | Some(SVG)) {
            return None;
        }
        match (self, node.tag_name().name()) {
            (Self::Elements, "text") | (Self::Runs, "a" | "tspan") => Some(Self::Runs),
            (Self::Elements, "use") | (Self::Runs, "tref") => Some(Self::Nothing),
            (Self::Elements, name) => ELEMENTS.contains(&name).then_some(Self::Elements),
            (Self::Runs, "textPath") => node
                .parent()
                .is_some_and(|text| text.tag_name().name() == "text")
                .then_some(Self::Runs),
            _ => None,
        }
    }
}

/// The elements of a document by their ids.
pub(super) struct Names<'a, 'input> {
    first: HashMap<&'a str, Node<'a, 'input>>,
    last: HashMap<&'a str, Node<'a, 'input>>,
    /// The last run of a text with an id. A text that is used keeps the ids of its runs in each
    /// copy, so a run may come after an element that stands behind it in the document.
    runs: HashMap<&'a str, Node<'a, 'input>>,
    nodes: usize,
}

impl<'a, 'input> Names<'a, 'input> {
    pub(super) fn of(doc: &'a Document<'input>) -> Self {
        let nodes = doc.root().descendants();
        let mut names = Self {
            first: HashMap::new(),
            last: HashMap::new(),
            runs: HashMap::new(),
            nodes: nodes.len(),
        };
        let mut keeps = vec![Keeps::Nothing; names.nodes];
        // An element comes after the one it stands in.
        for node in nodes {
            let at = node.id().get_usize();
            let Some(parent) = node.parent() else {
                keeps[at] = Keeps::Elements;
                continue;
            };
            if let Some(id) = node.attribute("id") {
                names.first.entry(id).or_insert(node);
            }
            let around = keeps[parent.id().get_usize()];
            let Some(inside) = around.inside(node) else {
                continue;
            };
            keeps[at] = inside;
            let Some(id) = kept_id(node) else {
                continue;
            };
            match around {
                Keeps::Runs => names.runs.insert(id, node),
                _ => names.last.insert(id, node),
            };
        }
        names
    }

    /// The elements a reference to `id` may lead to: one, or the last run of a text beside it.
    pub(super) fn all(&self, id: &str, takes: Takes) -> Vec<Node<'a, 'input>> {
        let maps = match takes {
            Takes::First => [Some(&self.first), None],
            Takes::Last => [Some(&self.last), Some(&self.runs)],
        };
        maps.into_iter()
            .flatten()
            .filter_map(|map| map.get(id).copied())
            .collect()
    }

    /// The nodes gone through to find the first element of `id` without a map.
    pub(super) fn before(&self, id: &str) -> usize {
        self.first
            .get(id)
            .map_or(self.nodes, |node| node.id().get_usize())
    }

    pub(super) fn nodes(&self) -> usize {
        self.nodes
    }
}

/// The id `usvg` keeps of `node`: the first attribute of that name, in no namespace or in one of
/// those it reads.
fn kept_id<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == "id" && matches!(a.namespace(), None | Some(SVG | XLINK | XML)))
        .map(|a| a.value())
}

/// The id `node` refers to by `href`, and the element it takes. The attribute without a prefix
/// goes before the one of XLink, but for a `tref` the other way round; a link in a drawing leads
/// nowhere.
pub(super) fn href<'a>(node: Node<'a, '_>) -> Option<(&'a str, Takes)> {
    let plain = || {
        node.attributes()
            .find(|a| a.name() == "href" && a.namespace().is_none())
            .map(|a| a.value())
    };
    let linked = || node.attribute((XLINK, "href"));
    let (value, takes) = match node.tag_name().name() {
        "a" | "tspan" => return None,
        "use" => (plain().or_else(linked), Takes::First),
        "tref" => (linked().or_else(|| node.attribute("href")), Takes::First),
        _ => (plain().or_else(linked), Takes::Last),
    };
    IRI::from_str(value?).ok().map(|iri| (iri.0, takes))
}

/// The ids the property `name` refers to by its `value`. A value its parser does not read leads
/// nowhere, and a filter list leads to what stands before the part that is not read.
pub(super) fn targets<'v>(name: &str, value: &'v str) -> Vec<&'v str> {
    match name {
        "fill" | "stroke" => match Paint::from_str(value) {
            Ok(Paint::FuncIRI(target, _)) => vec![target],
            _ => Vec::new(),
        },
        "clip-path" | "mask" | "marker" | "marker-start" | "marker-mid" | "marker-end" => {
            FuncIRI::from_str(value).map_or_else(|_| Vec::new(), |iri| vec![iri.0])
        }
        "filter" => {
            let listed: Vec<&str> = FilterValueListParser::from(value)
                .filter_map(|function| match function {
                    Ok(FilterValue::Url(target)) => Some(target),
                    _ => None,
                })
                .collect();
            // Rings of filters are looked for by the whole value, which may be quoted.
            match FuncIRI::from_str(value) {
                Ok(iri) if listed.is_empty() => vec![iri.0],
                _ => listed,
            }
        }
        _ => Vec::new(),
    }
}
