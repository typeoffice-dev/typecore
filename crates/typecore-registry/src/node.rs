//! The tree a deck's sources evaluate to: components with props and children.

use std::borrow::{Borrow, Cow};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::hash::{BuildHasherDefault, Hasher};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Serialize;
use typecore_ooxml::value::XsdDouble;

/// A prop value as the JSX runtime hands it over. Equality is total: a number equals
/// another when both are `NaN` or their bits are equal ([`XsdDouble`]), so a tree whose
/// props hold a `NaN` (an imported SmartArt layout's rule factors) equals itself.
#[derive(Debug, Clone)]
pub enum Prop {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    List(Vec<Prop>),
    Object(BTreeMap<String, Prop>),
}

impl PartialEq for Prop {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Prop::Null, Prop::Null) => true,
            (Prop::Bool(a), Prop::Bool(b)) => a == b,
            (Prop::Number(a), Prop::Number(b)) => XsdDouble::from(*a) == XsdDouble::from(*b),
            (Prop::String(a), Prop::String(b)) => a == b,
            (Prop::List(a), Prop::List(b)) => a == b,
            (Prop::Object(a), Prop::Object(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Prop {}

/// Where a node was written: the source file and the range of its JSX element, lines and
/// columns from 1, columns in UTF-16 code units, the end exclusive. A source that records
/// no end has its end at its start.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct Source {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}

/// One step of an element path: a component and what names it among its parent's
/// element children, its explicit `key` or else its index among them from 0. A keyed
/// step holds no index, so a keyed element stands at the same path when siblings are
/// inserted or removed before it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PathStep {
    pub component: String,
    pub name: StepName,
}

/// What names a step among its parent's element children.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StepName {
    /// The element's explicit `key`.
    Key(String),
    /// The element's index among the element children, from 0, for an element with no key.
    Index(usize),
}

impl PathStep {
    /// The step of a `component` element with `key`, standing at `index` among its parent's
    /// element children: named by its key when it has one, else by its index.
    pub fn new(component: impl Into<String>, key: Option<String>, index: usize) -> Self {
        PathStep {
            component: component.into(),
            name: match key {
                Some(k) => StepName::Key(k),
                None => StepName::Index(index),
            },
        }
    }
}

/// A path looked up by its steps: its hash and order are those of its steps.
impl Borrow<[PathStep]> for ElementPath {
    fn borrow(&self) -> &[PathStep] {
        &self.0
    }
}

impl fmt::Display for PathStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            StepName::Key(k) => write!(f, "{}[{k:?}]", self.component),
            StepName::Index(i) => write!(f, "{}[{i}]", self.component),
        }
    }
}

/// Where an element stands in the tree its deck evaluates to, from the root: the JSX
/// element path of the element's provenance (`docs/design/model.md`, identifiers). It
/// travels as its text, `Deck[0]/Slide["intro"]/Box[1]`. Empty for a node no evaluation
/// placed.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElementPath(pub Vec<PathStep>);

impl ElementPath {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The path of a child of this element.
    pub fn child(&self, step: PathStep) -> ElementPath {
        let mut steps = self.0.clone();
        steps.push(step);
        ElementPath(steps)
    }
}

impl fmt::Display for ElementPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, step) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            write!(f, "{step}")?;
        }
        Ok(())
    }
}

impl Serialize for ElementPath {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl JsonSchema for ElementPath {
    fn schema_name() -> Cow<'static, str> {
        "ElementPath".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": ELEMENT_PATH_DESCRIPTION,
            "type": "string",
        })
    }
}

/// What a schema says of an [`ElementPath`].
pub const ELEMENT_PATH_DESCRIPTION: &str = "Where an element stands in the evaluated tree, from the root: each step a component and its key in quotes or its index among its parent's element children, joined by `/`.";

/// `schema` with each description of an [`ElementPath`] given `example`, one of the product's
/// own paths ([`crate::ProductComponents::element_path_example`]).
pub fn element_path_described(schema: &mut serde_json::Value, example: &str) {
    match schema {
        serde_json::Value::Object(map) => {
            if map.get("description").and_then(serde_json::Value::as_str)
                == Some(ELEMENT_PATH_DESCRIPTION)
            {
                let stated = ELEMENT_PATH_DESCRIPTION.trim_end_matches('.');
                map.insert(
                    "description".to_owned(),
                    serde_json::Value::String(format!("{stated} (`{example}`).")),
                );
            }
            for value in map.values_mut() {
                element_path_described(value, example);
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                element_path_described(value, example);
            }
        }
        _ => {}
    }
}

/// A component instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub component: String,
    /// The JSX `key`, which names the node among its siblings.
    pub key: Option<String>,
    pub props: BTreeMap<String, Prop>,
    pub children: Children,
    pub source: Option<Source>,
    /// The call positions of the function components the node was built in, innermost
    /// first.
    pub call_stack: Vec<Source>,
    /// Where the node stands in the evaluated tree.
    pub path: ElementPath,
    /// The item indexes of the `map` callbacks the node was built in, by site and innermost
    /// first: entry 0 holds the callbacks its element is written in, entry `n` those the
    /// call `call_stack[n - 1]` is written in. Entries left out at the end are empty.
    pub map_items: Vec<Vec<usize>>,
}

impl Node {
    /// A node with no key, props, children or source.
    pub fn new(component: impl Into<String>) -> Self {
        Node {
            component: component.into(),
            key: None,
            props: BTreeMap::new(),
            children: Children::default(),
            source: None,
            call_stack: Vec::new(),
            path: ElementPath::default(),
            map_items: Vec::new(),
        }
    }

    /// The node standing at `path`, this one or one under it: one child looked for at each
    /// level, so finding a node costs the depth of the tree.
    pub fn at(&self, path: &[PathStep]) -> Option<&Node> {
        if self.path.0 == path {
            return Some(self);
        }
        self.children.iter().find_map(|child| match child {
            Child::Node(n) if path.starts_with(&n.path.0) => n.at(path),
            _ => None,
        })
    }

    /// Gives this node, as the root of an evaluated tree, and every node under it its
    /// element path.
    pub fn assign_paths(&mut self) {
        let root = ElementPath::default().child(PathStep::new(
            self.component.clone(),
            self.key.clone(),
            0,
        ));
        self.assign_path(root);
    }

    /// [`Node::assign_paths`] for a tree some of whose subtrees were taken from a tree it
    /// assigned before: a node already standing at the path it is given keeps the paths
    /// under it, which derive from that path alone, and its children are not copied.
    pub fn assign_paths_reusing(&mut self) {
        let root = ElementPath::default().child(PathStep::new(
            self.component.clone(),
            self.key.clone(),
            0,
        ));
        self.assign_path_reusing(root);
    }

    /// [`Node::assign_paths_reusing`] for a node standing at `path` in its tree.
    pub fn assign_paths_at(&mut self, path: ElementPath) {
        self.assign_path_reusing(path);
    }

    fn assign_path_reusing(&mut self, path: ElementPath) {
        if !path.0.is_empty() && self.path == path {
            return;
        }
        // A child already standing at its path is left untouched, its children not copied.
        let stands = |n: &Node, index: usize| {
            n.path.0.split_last().is_some_and(|(last, before)| {
                before == path.0.as_slice()
                    && last.component == n.component
                    && match (&last.name, &n.key) {
                        (StepName::Key(k), Some(key)) => k == key,
                        (StepName::Index(i), None) => *i == index,
                        _ => false,
                    }
            })
        };
        let mut index = 0;
        let moved: Vec<usize> = self
            .children
            .iter()
            .enumerate()
            .filter_map(|(at, child)| match child {
                Child::Node(n) => {
                    index += 1;
                    (!stands(n, index - 1)).then_some(at)
                }
                Child::Text(_) => None,
            })
            .collect();
        if !moved.is_empty() {
            let mut index = 0;
            for (at, child) in self.children.iter_mut().enumerate() {
                if let Child::Node(n) = child {
                    if moved.contains(&at) {
                        let step = PathStep::new(n.component.clone(), n.key.clone(), index);
                        n.assign_path_reusing(path.child(step));
                    }
                    index += 1;
                }
            }
        }
        self.path = path;
    }

    fn assign_path(&mut self, path: ElementPath) {
        let mut index = 0;
        for child in &mut self.children {
            if let Child::Node(n) = child {
                let step = PathStep::new(n.component.clone(), n.key.clone(), index);
                n.assign_path(path.child(step));
                index += 1;
            }
        }
        self.path = path;
    }

    /// Adds a prop.
    pub fn prop(mut self, name: &str, value: Prop) -> Self {
        self.props.insert(name.to_string(), value);
        self
    }

    /// Adds a child.
    pub fn child(mut self, child: impl Into<Child>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Sets the key.
    pub fn keyed(mut self, key: &str) -> Self {
        self.key = Some(key.to_string());
        self
    }
}

/// A node's children, shared by the copies of the node until one of them changes them: a copy
/// of a tree (the tree a build kept beside the tree it built) holds each subtree once, and a
/// change to one copy clones only the lists on the way to it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Children(Arc<Vec<Child>>);

impl Children {
    /// The children as an owned list: taken when no other copy shares them, else a copy of
    /// the list whose children still share their own.
    pub fn into_vec(self) -> Vec<Child> {
        Arc::try_unwrap(self.0).unwrap_or_else(|shared| (*shared).clone())
    }
}

impl fmt::Debug for Children {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Deref for Children {
    type Target = Vec<Child>;

    fn deref(&self) -> &Vec<Child> {
        &self.0
    }
}

impl DerefMut for Children {
    fn deref_mut(&mut self) -> &mut Vec<Child> {
        Arc::make_mut(&mut self.0)
    }
}

impl From<Vec<Child>> for Children {
    fn from(children: Vec<Child>) -> Self {
        Children(Arc::new(children))
    }
}

impl FromIterator<Child> for Children {
    fn from_iter<I: IntoIterator<Item = Child>>(iter: I) -> Self {
        Children(Arc::new(iter.into_iter().collect()))
    }
}

impl Extend<Child> for Children {
    fn extend<I: IntoIterator<Item = Child>>(&mut self, iter: I) {
        Arc::make_mut(&mut self.0).extend(iter);
    }
}

impl IntoIterator for Children {
    type Item = Child;
    type IntoIter = std::vec::IntoIter<Child>;

    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl<'a> IntoIterator for &'a Children {
    type Item = &'a Child;
    type IntoIter = std::slice::Iter<'a, Child>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut Children {
    type Item = &'a mut Child;
    type IntoIter = std::slice::IterMut<'a, Child>;

    fn into_iter(self) -> Self::IntoIter {
        Arc::make_mut(&mut self.0).iter_mut()
    }
}

/// A hasher for keys a deck's author writes, which need not withstand keys chosen to
/// collide: each word folded in by a rotate, an exclusive or and a multiply (the recipe of
/// rustc's FxHash), far cheaper than the default for the short strings of element paths.
/// The multiply carries each bit upwards only, so the low bits a hash table picks its slot by
/// would depend on a few input bits alone: the hash is turned at the end to bring the mixed
/// high bits down, and paths that differ in one key spread over the table.
#[derive(Debug, Default, Clone, Copy)]
pub struct FastHasher(u64);

const FAST_SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

impl FastHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(FAST_SEED);
    }
}

impl Hasher for FastHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.add(u64::from_le_bytes(*word));
        }
        if !rest.is_empty() {
            let mut word = [0u8; 8];
            word[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, n: u8) {
        self.add(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.add(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }

    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }

    fn finish(&self) -> u64 {
        self.0.rotate_left(FAST_TURN)
    }
}

/// How far [`FastHasher::finish`] turns the hash: the low bits then come from the middle of
/// the last product, which every input bit below them reaches.
const FAST_TURN: u32 = 26;

/// Builds [`FastHasher`]s.
pub type FastBuild = BuildHasherDefault<FastHasher>;
/// A map by element path.
pub type PathMap<V> = HashMap<ElementPath, V, FastBuild>;
/// A set of element paths.
pub type PathSet = HashSet<ElementPath, FastBuild>;

/// A child of a node: another node, or text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Child {
    Node(Shared),
    Text(String),
}

impl From<Node> for Child {
    fn from(n: Node) -> Self {
        Child::Node(n.into())
    }
}

/// A node held by its parent, shared by the copies of the tree until one of them changes it: a
/// copy of a subtree is one count, and a change through `&mut` copies the node alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Shared(Arc<Node>);

impl Shared {
    /// The node, taken when no other copy shares it, else copied.
    pub fn into_inner(self) -> Node {
        Arc::try_unwrap(self.0).unwrap_or_else(|shared| (*shared).clone())
    }

    /// Where the node is held: the same for every copy of it.
    pub fn as_ptr(&self) -> *const Node {
        Arc::as_ptr(&self.0)
    }

    /// Whether `a` and `b` are the same node, not merely equal ones.
    pub fn ptr_eq(a: &Shared, b: &Shared) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }

    /// Whether no other copy shares the node.
    pub fn is_last(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }
}

impl From<Shared> for Child {
    fn from(n: Shared) -> Self {
        Child::Node(n)
    }
}

impl From<Node> for Shared {
    fn from(node: Node) -> Self {
        Shared(Arc::new(node))
    }
}

impl From<Shared> for Node {
    fn from(shared: Shared) -> Self {
        shared.into_inner()
    }
}

impl Deref for Shared {
    type Target = Node;

    fn deref(&self) -> &Node {
        &self.0
    }
}

impl DerefMut for Shared {
    fn deref_mut(&mut self) -> &mut Node {
        Arc::make_mut(&mut self.0)
    }
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl PartialEq<Node> for Shared {
    fn eq(&self, other: &Node) -> bool {
        *self.0 == *other
    }
}

impl From<&str> for Child {
    fn from(s: &str) -> Self {
        Child::Text(s.to_string())
    }
}

impl From<&str> for Prop {
    fn from(s: &str) -> Self {
        Prop::String(s.to_string())
    }
}

/// Builds a `Prop::Object` from `(name, value)` pairs.
pub fn object<const N: usize>(entries: [(&str, Prop); N]) -> Prop {
    Prop::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}
