//! One build of a document and everything its queries answer from it.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use typecore_doc::{Built, Files, is_module};
use typecore_lang::CheckReport;
use typecore_registry::{Child, Diagnostic, Node};

use crate::{Analysed, LspProduct};

/// The nodes of a tree by where their elements start (file, line, column), each as its child
/// indexes from the root.
pub(crate) type NodePlaces = BTreeMap<(String, u32, u32), Vec<Vec<usize>>>;

/// One build of a document and everything its queries answer from it.
pub struct Snapshot<P: LspProduct> {
    /// The document's edit count the build saw.
    pub generation: u64,
    /// The module sources as built, by document path: the text its source positions count in.
    pub texts: BTreeMap<String, Arc<str>>,
    /// Every diagnostic of the build, its review and its plan file.
    pub report: CheckReport,
    /// The tree the sources evaluated to; none where they did not.
    pub tree: Option<Node>,
    /// Whether the document built: a build that did answers the queries until the next that does.
    pub built: bool,
    /// The product's layout report and context, where the document built and the owner of the
    /// builds makes them with each: an owner that reads the layout of the elements asked about
    /// alone gives it with the question ([`HoverPlace::text`](crate::HoverPlace::text)).
    pub layout: Option<P::Layout>,
    pub context: Option<P::Context>,
    /// The product's diagnostic where the document's declarations differ from what its build
    /// gives.
    pub types_stale: Option<Diagnostic>,
    /// Every node of the evaluated tree by where its element starts (file, line, column),
    /// as its child indexes from the root; made when a node is first asked for.
    nodes: OnceLock<NodePlaces>,
}

impl<P: LspProduct> Snapshot<P> {
    /// The build of the edit count `generation` that read `texts`, `built` telling whether the
    /// document built, with no answer of the product's beside its report.
    pub fn new(
        generation: u64,
        texts: BTreeMap<String, Arc<str>>,
        report: CheckReport,
        tree: Option<Node>,
        built: bool,
    ) -> Self {
        Snapshot {
            generation,
            texts,
            report,
            tree,
            built,
            layout: None,
            context: None,
            types_stale: None,
            nodes: OnceLock::new(),
        }
    }

    /// The build of `files` at the edit count `generation` that `product` analysed, with the
    /// built document it made where the files built.
    pub fn of_analysis(
        generation: u64,
        product: &P,
        files: &Files,
        analysed: Analysed<P::Layout, P::Context>,
    ) -> (Self, Option<Built>) {
        let Analysed {
            run,
            layout,
            context,
        } = analysed;
        let types_stale = run.built.as_ref().and_then(|b| product.stale(files, b));
        let texts = module_texts(files);
        let built = run.built.is_some();
        let snapshot = Snapshot {
            layout,
            context,
            types_stale,
            ..Snapshot::new(generation, texts, run.report, run.tree, built)
        };
        (snapshot, run.built)
    }

    /// The node at child indexes `address` from the root.
    pub(crate) fn node(&self, address: &[usize]) -> Option<&Node> {
        let mut node = self.tree.as_ref()?;
        for &i in address {
            node = children(node).nth(i)?;
        }
        Some(node)
    }

    /// The nodes whose element starts at `source`'s start.
    pub(crate) fn nodes_at(&self, file: &str, line: u32, column: u32) -> Vec<&Node> {
        self.nodes
            .get_or_init(|| self.tree.as_ref().map(index_nodes).unwrap_or_default())
            .get(&(file.to_string(), line, column))
            .into_iter()
            .flatten()
            .filter_map(|a| self.node(a))
            .collect()
    }

    /// The text a source position of the build counts in.
    pub fn text(&self, file: &str) -> Option<&str> {
        self.texts.get(file).map(|t| &**t)
    }
}

/// The module texts of `files`, as a build of them reads them.
pub fn module_texts(files: &Files) -> BTreeMap<String, Arc<str>> {
    files
        .iter()
        .filter(|(p, _)| is_module(p))
        .map(|(p, b)| (p.clone(), Arc::from(String::from_utf8_lossy(b).as_ref())))
        .collect()
}

/// The element children of a node.
pub(crate) fn children(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// Every node of `root` by where its element starts.
fn index_nodes(root: &Node) -> NodePlaces {
    let mut out: BTreeMap<(String, u32, u32), Vec<Vec<usize>>> = BTreeMap::new();
    let mut stack = vec![(root, Vec::new())];
    while let Some((node, address)) = stack.pop() {
        if let Some(s) = &node.source {
            out.entry((s.file.clone(), s.line, s.column))
                .or_default()
                .push(address.clone());
        }
        for (i, child) in children(node).enumerate() {
            let mut a = address.clone();
            a.push(i);
            stack.push((child, a));
        }
    }
    out
}
