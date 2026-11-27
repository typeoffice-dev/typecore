//! The keys an import gives the shapes of a part (`docs/design/import-restructuring.md`,
//! keys), and what makes a key unusable.
//!
//! A reference field typed as a shape id holds a shape number or, as text that is no number,
//! the key of a shape of the same part. A key that reads as a number could not be told from
//! a shape number, so the writer refuses it and an import never gives one.

use std::collections::{BTreeMap, BTreeSet};
use std::slice;

use typecore_model::references::is_vml_shape_id;

use crate::node::{Child, Node, Prop};
use crate::units::number;
use crate::write::{ALTERNATE_CONTENT, PRESERVED};

/// How many words of a shape's text its key is made of.
const TEXT_WORDS: usize = 4;

/// What an import decides about the keys it gives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyRules {
    /// Glob patterns (`*` for any run of characters, `?` for one) that match the names a
    /// generator gives a shape (`Rectangle 14`), whole. A shape with such a name takes its
    /// key from its position, not from its name. Empty by default: which names a tool
    /// generates is the project's to say.
    pub generated_names: Vec<String>,
    /// The key to give a shape whose `a16:creationId` is the ID, ahead of every rule: the
    /// key the element of that ID has in another build of the deck, for a PPTX coming back
    /// from PowerPoint (`docs/design/deck-inputs.md`, 「돌아온 PPTX의 대응」). Empty by default.
    pub creation_keys: BTreeMap<String, String>,
}

impl KeyRules {
    fn generated(&self, name: &str) -> bool {
        self.generated_names
            .iter()
            .any(|pattern| glob_matches(pattern, name))
    }
}

/// Whether a reference value names a shape by number (digits, or a VML shape id) rather
/// than by key. An empty value is no key.
pub fn is_shape_number(value: &str) -> bool {
    value.bytes().all(|b| b.is_ascii_digit()) || is_vml_shape_id(value)
}

/// Whether `key` could not be told from a shape number.
pub fn key_is_shape_number(key: &str) -> bool {
    !key.is_empty() && is_shape_number(key)
}

/// `GraphicFrame` as `graphic-frame`.
pub fn kebab(component: &str) -> String {
    let mut out = String::with_capacity(component.len() + 4);
    for (i, c) in component.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('-');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The first `words` words of `text`, in lower case, joined by `-`: a word is a run of
/// letters and digits (Hangul and the other scripts included), so the result holds no
/// character a key could not.
pub fn slug(text: &str, words: usize) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(words)
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether `pattern` (`*`: any run of characters, `?`: one character) matches all of `text`.
pub fn glob_matches(pattern: &str, text: &str) -> bool {
    let (pattern, text): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), text.chars().collect());
    // The text positions the pattern prefix read so far can end at.
    let mut reach = vec![false; text.len() + 1];
    reach[0] = true;
    for p in pattern {
        let mut next = vec![false; text.len() + 1];
        match p {
            '*' => {
                let mut open = false;
                for (at, slot) in next.iter_mut().enumerate() {
                    open |= reach[at];
                    *slot = open;
                }
            }
            _ => {
                for at in 0..text.len() {
                    next[at + 1] = reach[at] && (p == '?' || text[at] == p);
                }
            }
        }
        reach = next;
    }
    reach[text.len()]
}

/// What a shape says about itself that a key is made of.
struct Facts {
    /// The shape number (`p:cNvPr@id`) as written.
    id: Option<String>,
    /// The `a16:creationId` its `p:cNvPr` holds.
    creation_id: Option<String>,
    name: Option<String>,
    /// The placeholder kind (`title`, `body`, `obj` when no type is given) and its `idx`.
    placeholder: Option<(String, String)>,
    /// The words of the shape's text.
    text: String,
}

fn text_of(value: &Prop) -> Option<String> {
    match value {
        Prop::String(s) => Some(s.clone()),
        Prop::Number(n) => Some(number(*n)),
        _ => None,
    }
}

fn object(value: Option<&Prop>) -> Option<&BTreeMap<String, Prop>> {
    match value {
        Some(Prop::Object(o)) => Some(o),
        _ => None,
    }
}

/// The first non-visual properties prop (`nvSpPr`, `nvPicPr`, `nvGraphicFramePr`, ...) of
/// `props`.
fn non_visual_in(props: &BTreeMap<String, Prop>) -> Option<&BTreeMap<String, Prop>> {
    props
        .iter()
        .find(|(name, value)| name.starts_with("nv") && matches!(value, Prop::Object(_)))
        .and_then(|(_, value)| object(Some(value)))
}

/// The non-visual properties of a shape: its own prop or, for a chart or a diagram, the
/// prop of the frame it keeps.
fn non_visual(node: &Node) -> Option<&BTreeMap<String, Prop>> {
    non_visual_in(&node.props).or_else(|| non_visual_in(object(node.props.get("graphicFrame"))?))
}

/// The `a16:creationId` among the extensions of a `p:cNvPr` prop.
fn creation_id(c_nv_pr: &BTreeMap<String, Prop>) -> Option<String> {
    let exts = object(c_nv_pr.get("extLst"))?.get("ext")?;
    let one = slice::from_ref(exts);
    let exts = match exts {
        Prop::List(items) => items.as_slice(),
        _ => one,
    };
    exts.iter().find_map(|ext| {
        let ext = object(Some(ext))?;
        let id = object(ext.get("creationId"))?.get("id")?;
        text_of(id)
    })
}

/// The text of a run list or a single run: the `t` of each run, in order.
fn run_text(value: &Prop, out: &mut String) {
    match value {
        Prop::List(items) => items.iter().for_each(|i| run_text(i, out)),
        Prop::Object(o) => {
            if let Some(Prop::String(t)) = o.get("t") {
                out.push_str(t);
            }
        }
        _ => {}
    }
}

/// The text of one paragraph: runs and fields in order, a line break as a space.
fn paragraph_text(paragraph: &BTreeMap<String, Prop>) -> String {
    let mut out = String::new();
    // Mixed runs are one list of single-entry `{ r | br | fld: value }` objects.
    let mixed = paragraph.values().find_map(|v| match v {
        Prop::List(items)
            if !items.is_empty()
                && items.iter().all(|i| {
                    matches!(i, Prop::Object(o) if o.len() == 1
                        && o.keys().all(|k| ["r", "br", "fld"].contains(&k.as_str())))
                }) =>
        {
            Some(items)
        }
        _ => None,
    });
    match mixed {
        Some(items) => {
            for item in items {
                let Prop::Object(o) = item else { continue };
                for (kind, value) in o {
                    if kind == "br" {
                        out.push(' ');
                    } else {
                        run_text(value, &mut out);
                    }
                }
            }
        }
        None => {
            for kind in ["r", "fld"] {
                if let Some(runs) = paragraph.get(kind) {
                    run_text(runs, &mut out);
                }
            }
        }
    }
    out
}

fn facts(node: &Node, shape: &str) -> Facts {
    let mut facts = Facts {
        id: None,
        creation_id: None,
        name: None,
        placeholder: None,
        text: String::new(),
    };
    if let Some(nv) = non_visual(node) {
        if let Some(c_nv_pr) = object(nv.get("cNvPr")) {
            facts.id = c_nv_pr.get("id").and_then(text_of);
            facts.name = c_nv_pr
                .get("name")
                .and_then(text_of)
                .filter(|n| !n.is_empty());
            facts.creation_id = creation_id(c_nv_pr);
        }
        let placeholder = object(nv.get("nvPr")).and_then(|pr| match pr.get("ph")? {
            Prop::Bool(true) => Some(BTreeMap::new()),
            Prop::Object(ph) => Some(ph.clone()),
            _ => None,
        });
        if let Some(ph) = placeholder {
            facts.placeholder = Some((
                ph.get("type")
                    .and_then(text_of)
                    .unwrap_or_else(|| "obj".into()),
                ph.get("idx")
                    .and_then(text_of)
                    .unwrap_or_else(|| "0".into()),
            ));
        }
    }
    if node.component == shape
        && let Some(Prop::List(paragraphs)) =
            object(node.props.get("txBody")).and_then(|b| b.get("p"))
    {
        let words: Vec<String> = paragraphs
            .iter()
            .filter_map(|p| match p {
                Prop::Object(o) => Some(paragraph_text(o)),
                _ => None,
            })
            .collect();
        facts.text = words.join(" ");
    }
    facts
}

/// The shapes of a part in document order: the nodes of `children` and, inside a group or the
/// branches of alternate content, theirs. Nodes that hold no shape of their own (alternate
/// content, XML kept as written) are not visited.
fn visit(children: &mut [Child], group: &str, f: &mut impl FnMut(&mut Node)) {
    for child in children {
        let Child::Node(node) = child else { continue };
        match node.component.as_str() {
            PRESERVED => {}
            ALTERNATE_CONTENT => {
                for branch in &mut node.children {
                    if let Child::Node(b) = branch {
                        visit(&mut b.children, group, f);
                    }
                }
            }
            component => {
                let is_group = component == group;
                f(node);
                if is_group {
                    visit(&mut node.children, group, f);
                }
            }
        }
    }
}

/// What a shape's key is chosen from: its placeholder's kind and `idx`, its text, its name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyFacts<'a> {
    pub placeholder: Option<(&'a str, &'a str)>,
    pub text: &'a str,
    pub name: Option<&'a str>,
}

/// The key the design's order (`docs/design/import-restructuring.md`, 「키」) gives the
/// `ordinal`-th `component` of its part (from 1): its placeholder kind, with its `idx` where
/// another shape of the part has that kind (`shared_kind`); the first words of its text; its
/// name unless a generator gave it; its component and place. A key that would read as a shape
/// number takes the component in front. The caller keeps it unique in the part.
pub fn wanted_key(
    rules: &KeyRules,
    facts: &KeyFacts<'_>,
    component: &str,
    ordinal: usize,
    shared_kind: bool,
) -> String {
    let component = kebab(component);
    let wanted = match facts.placeholder {
        Some((kind, idx)) if shared_kind => format!("{kind}-{idx}"),
        Some((kind, _)) => kind.to_string(),
        None => Some(slug(facts.text, TEXT_WORDS))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                facts
                    .name
                    .filter(|n| !rules.generated(n))
                    .map(|n| slug(n, usize::MAX))
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| format!("{component}-{ordinal}")),
    };
    if key_is_shape_number(&wanted) {
        format!("{component}-{wanted}")
    } else {
        wanted
    }
}

/// Gives every shape among `shapes` (and inside groups and alternate content) a key, in
/// the order the design gives: its placeholder kind, the first words of its text, its name
/// unless a generator gave it, its component and place. A key already given is kept. Keys
/// are unique among the part's shapes, and none reads as a shape number.
///
/// Returns the key of each shape number (`p:cNvPr@id`) the shapes state, the first shape to
/// state a number taking it, for the references that name shapes by number.
pub fn assign(
    rules: &KeyRules,
    shape: &str,
    group: &str,
    shapes: &mut [Child],
) -> BTreeMap<String, String> {
    // A placeholder kind that more than one shape has is told apart by `idx`.
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    visit(shapes, group, &mut |node| {
        if let Some((kind, _)) = facts(node, shape).placeholder {
            *kinds.entry(kind).or_default() += 1;
        }
    });
    // The keys the shapes of a known creation ID take, which no other shape takes by a rule.
    let mut reserved: BTreeSet<String> = BTreeSet::new();
    visit(shapes, group, &mut |node| {
        if node.key.is_none()
            && let Some(key) = facts(node, shape)
                .creation_id
                .and_then(|id| rules.creation_keys.get(&id))
        {
            reserved.insert(key.clone());
        }
    });
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut ordinals: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_id: BTreeMap<String, String> = BTreeMap::new();
    visit(shapes, group, &mut |node| {
        let facts = facts(node, shape);
        let component = kebab(&node.component);
        let ordinal = ordinals.entry(component.clone()).or_default();
        *ordinal += 1;
        let returned = facts
            .creation_id
            .as_ref()
            .and_then(|id| rules.creation_keys.get(id))
            .filter(|key| !used.contains(*key));
        let key = match (node.key.clone(), returned) {
            (Some(given), _) => given,
            (None, Some(key)) => key.clone(),
            (None, None) => {
                let shared = facts
                    .placeholder
                    .as_ref()
                    .is_some_and(|(kind, _)| kinds.get(kind).copied().unwrap_or(0) > 1);
                let wanted = wanted_key(
                    rules,
                    &KeyFacts {
                        placeholder: facts
                            .placeholder
                            .as_ref()
                            .map(|(k, i)| (k.as_str(), i.as_str())),
                        text: &facts.text,
                        name: facts.name.as_deref(),
                    },
                    &node.component,
                    *ordinal,
                    shared,
                );
                let mut key = wanted.clone();
                let mut n = 2;
                while reserved.contains(&key) || !used.insert(key.clone()) {
                    key = format!("{wanted}-{n}");
                    n += 1;
                }
                key
            }
        };
        used.insert(key.clone());
        if let Some(id) = facts.id {
            by_id.entry(id).or_insert_with(|| key.clone());
        }
        node.key = Some(key);
    });
    by_id
}

#[cfg(test)]
mod tests;
