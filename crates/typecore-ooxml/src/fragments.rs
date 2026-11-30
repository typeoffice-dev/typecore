//! The element and choice traits, fragment reading and writing, and alternate content assembly.

use super::*;

/// A type that reads itself from an element and writes itself back as one.
pub trait Element: Sized {
    fn read(r: &mut Reader<'_>, start: &Start) -> Result<Self, ReadError>;
    fn write(&self, w: &mut Writer, name: &str);
    /// The schema-required attributes and children this value lacks, as XML names,
    /// its descendants' included.
    fn missing_required(&self, out: &mut Vec<String>);
    /// Calls `f` with the complex type and the undeclared content of this value and
    /// of every descendant, in document order.
    fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown));
}

impl<T: Element> Element for Box<T> {
    fn read(r: &mut Reader<'_>, start: &Start) -> Result<Self, ReadError> {
        T::read(r, start).map(Box::new)
    }
    fn write(&self, w: &mut Writer, name: &str) {
        (**self).write(w, name)
    }
    fn missing_required(&self, out: &mut Vec<String>) {
        (**self).missing_required(out)
    }
    fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown)) {
        (**self).walk(f)
    }
}

/// A choice between elements: the variants a `#[ooxml(choice)]` enum declares.
pub trait Choice: Sized {
    fn matches(uri: &str, local: &str) -> bool;
    /// Whether `start` is read as a variant: its name matches, and a simple-content
    /// variant carries no attribute its type would drop (such an element is kept as an
    /// opaque fragment instead, the way an element the schema does not allow there is).
    fn matches_start(start: &Start) -> bool {
        Self::matches(&start.uri, &start.local)
    }
    fn read(r: &mut Reader<'_>, start: &Start) -> Result<Self, ReadError>;
    fn write(&self, w: &mut Writer);
    fn missing_required(&self, out: &mut Vec<String>);
    fn walk(&self, f: &mut dyn FnMut(&'static str, &Unknown));
}

/// Captures an element several variants of a choice name alike, and picks the variant
/// that reads it: the first of `candidates` whose type declares every child element the
/// input holds, else the first. The caller reads the captured fragment with a reader
/// [`Reader::branch`] makes.
pub fn capture_by_content(
    r: &mut Reader<'_>,
    start: &Start,
    candidates: &[TypeBinding],
) -> Result<(usize, Opaque), ReadError> {
    let raw = r.capture(start)?;
    let children = top_level_children(&raw.xml)?;
    let chosen = candidates
        .iter()
        .position(|b| b.declares_children(&children))
        .unwrap_or(0);
    Ok((chosen, raw))
}

impl Opaque {
    /// The namespace URI and local name of the fragment's root element.
    pub fn root_name(&self) -> Option<(String, String)> {
        let mut r = Reader::new(self.xml.as_bytes());
        r.root().ok().map(|s| (s.uri, s.local))
    }
}

/// Reads a fragment or a part whose root element is `T`.
pub fn read_fragment<T: Element>(xml: &[u8]) -> Result<T, ReadError> {
    let mut r = Reader::new(xml);
    let start = r.root()?;
    T::read(&mut r, &start)
}

/// Reads a fragment or a part whose root element is `T`, typing every `mc:Choice`
/// whose required namespaces are among `prefixes`.
pub fn read_understanding<T: Element>(xml: &[u8], prefixes: &[&str]) -> Result<T, ReadError> {
    read_understanding_with(xml, prefixes, &[])
}

/// Reads a fragment or a part whose root element is `T`, typing every `mc:Choice`
/// whose required namespaces are among `prefixes` or `uris`.
pub fn read_understanding_with<T: Element>(
    xml: &[u8],
    prefixes: &[&str],
    uris: &[&str],
) -> Result<T, ReadError> {
    let mut r = Reader::understanding_with(xml, prefixes, uris);
    let start = r.root()?;
    T::read(&mut r, &start)
}

/// [`read_understanding_with`], reading a product's elements at shared positions with
/// `extensions`' codecs.
pub fn read_extended<T: Element>(
    xml: &[u8],
    prefixes: &[&str],
    uris: &[&str],
    extensions: &'static ExtensionSet,
) -> Result<T, ReadError> {
    let mut r = Reader::understanding_with(xml, prefixes, uris).with_extensions(extensions);
    let start = r.root()?;
    T::read(&mut r, &start)
}

/// What a product reads its parts with: the namespace prefixes it models, the namespaces an
/// `mc:Choice` may require only to be required, and its codecs of the elements it places at
/// shared positions.
#[derive(Debug, Clone, Copy)]
pub struct PartReader {
    pub prefixes: &'static [&'static str],
    pub uris: &'static [&'static str],
    pub extensions: &'static ExtensionSet,
}

impl PartReader {
    /// Reads a part whose root element is `T` ([`read_extended`]).
    pub fn read<T: Element>(&self, xml: &[u8]) -> Result<T, ReadError> {
        read_extended(xml, self.prefixes, self.uris, self.extensions)
    }
}

/// Writes `value` as a root named `name`, declaring the namespaces it uses.
pub fn write_fragment<T: Element>(value: &T, name: &str) -> String {
    let mut w = Writer::default();
    value.write(&mut w, name);
    w.finish()
}

/// Whether a simple element's start tag `s` carries nothing its field drops: no attribute or,
/// for a field whose value sits in `value_attr`, that attribute alone. An element failing this
/// is kept whole, so an attribute nothing reads is never lost.
pub fn simple_start(s: &Start, value_attr: Option<&str>) -> bool {
    match (s.attrs.as_slice(), value_attr) {
        ([], _) => true,
        ([a], Some(name)) => a.uri.is_empty() && a.local == name,
        _ => false,
    }
}

/// The lexical value of the simple element `s` opened: its `value_attr` attribute when the
/// start tag carries it, otherwise its text. An element holding both is refused, since
/// either reading would drop the other.
pub fn simple_text(
    r: &mut Reader<'_>,
    s: &Start,
    name: &str,
    value_attr: Option<&str>,
) -> Result<String, ReadError> {
    let attr = value_attr.and_then(|v| {
        s.attrs
            .iter()
            .find(|a| a.uri.is_empty() && a.local == v)
            .map(|a| a.value.clone())
    });
    let text = r.text(s)?;
    match attr {
        None => Ok(text),
        Some(a) if text.trim().is_empty() => Ok(a),
        Some(a) => Err(bad_value(
            name,
            &a,
            &format!("the element also holds the text {text:?}"),
        )),
    }
}

pub fn bad_value(attr: &str, value: &str, e: &str) -> ReadError {
    err(format!("@{attr}={value:?}: {e}"))
}

pub fn unexpected_text(owner: &str, t: &str) -> ReadError {
    err(format!("text {t:?} inside element-only {owner}"))
}

/// Assembles a parent's children: `items` holds each declared field's written
/// children in field order; `order` is the read order to restore, used when it
/// names exactly the children present; `opaque` are the undeclared children with
/// their positions.
pub fn assemble(
    w: &mut Writer,
    items: Vec<Vec<Writer>>,
    order: &[u16],
    opaque: &[(usize, Opaque)],
    alternates: &[Alternate],
) {
    let counts: Vec<usize> = items.iter().map(Vec::len).collect();
    let mut queues: Vec<std::collections::VecDeque<Writer>> =
        items.into_iter().map(Into::into).collect();
    // The recorded order, reconciled with the children there are now: an entry for a
    // child no longer there is dropped, and a child the record lacks goes where the
    // schema puts it. Opaque children and alternate content keep their places among
    // the entries that remain.
    let (sequence, moved) = reconcile(order, &counts);
    let place = |at: usize| moved.get(at).copied().unwrap_or(sequence.len());
    let mut placed: Vec<Alternate> = Vec::new();
    for a in alternates {
        let start = place(a.at);
        let end = place(a.at + a.count);
        if order.is_empty() || end.saturating_sub(start) != a.count {
            // The children the alternate content held are not all there: written plain.
            continue;
        }
        let mut a = a.clone();
        a.at = start;
        placed.push(a);
    }
    let alternates = placed.as_slice();
    let opaque: Vec<(usize, Opaque)> = opaque
        .iter()
        .map(|(at, o)| (place(*at), o.clone()))
        .collect();
    let mut pending = opaque.iter().peekable();
    for (written, field) in sequence.iter().copied().enumerate() {
        while let Some((at, o)) = pending.peek() {
            if *at > written {
                break;
            }
            w.opaque(o);
            pending.next();
        }
        for a in alternates.iter().filter(|a| a.at == written && a.count > 0) {
            open_alternate(w, a);
        }
        if let Some(child) = queues[field].pop_front() {
            w.join(child);
        }
        for a in alternates
            .iter()
            .filter(|a| a.count > 0 && a.at + a.count == written + 1)
        {
            close_alternate(w, a);
        }
    }
    for (_, o) in pending {
        w.opaque(o);
    }
}

/// The order to write children in: `order` with the entries for children no longer there
/// dropped and the children it lacks inserted where the schema puts them, or schema order
/// when there is no record; and, for every boundary of the record (before entry `k`, and
/// after the last), the boundary it became.
fn reconcile(order: &[u16], counts: &[usize]) -> (Vec<usize>, Vec<usize>) {
    if order.is_empty() {
        let sequence: Vec<usize> = counts
            .iter()
            .enumerate()
            .flat_map(|(i, &n)| std::iter::repeat_n(i, n))
            .collect();
        // Opaque children count the declared children written before them, in schema
        // order, so their places stay as they are.
        let moved = (0..=sequence.len()).collect();
        return (sequence, moved);
    }
    let mut seen = vec![0usize; counts.len()];
    let mut sequence: Vec<usize> = Vec::new();
    // For each recorded entry, its place in `sequence` when kept.
    let mut kept: Vec<Option<usize>> = Vec::with_capacity(order.len());
    for &i in order {
        let i = i as usize;
        if i < counts.len() && seen[i] < counts[i] {
            kept.push(Some(sequence.len()));
            sequence.push(i);
            seen[i] += 1;
        } else {
            kept.push(None);
        }
    }
    for (i, &n) in counts.iter().enumerate() {
        for _ in seen[i]..n {
            let at = sequence
                .iter()
                .position(|&f| f > i)
                .unwrap_or(sequence.len());
            sequence.insert(at, i);
            for k in kept.iter_mut().flatten() {
                if *k >= at {
                    *k += 1;
                }
            }
        }
    }
    let mut moved: Vec<usize> = Vec::with_capacity(order.len() + 1);
    for b in 0..=order.len() {
        let next = kept[b.min(order.len())..]
            .iter()
            .flatten()
            .next()
            .copied()
            .unwrap_or(sequence.len());
        moved.push(next);
    }
    (sequence, moved)
}

fn open_alternate(w: &mut Writer, a: &Alternate) {
    w.open("mc:AlternateContent");
    for at in &a.attrs {
        w.unknown_attr(at);
    }
    w.close_start();
    for b in &a.branches {
        match b {
            Some(o) => w.opaque(o),
            None => {
                w.open(if a.chosen_fallback {
                    "mc:Fallback"
                } else {
                    "mc:Choice"
                });
                for (prefix, uri) in &a.chosen_namespaces {
                    w.out
                        .push_str(&format!(" xmlns:{prefix}=\"{}\"", escape_attr(uri)));
                    w.bind(prefix, uri);
                }
                for at in &a.chosen_attrs {
                    if at.local == "Requires" && at.uri.is_empty() {
                        w.note_prefixes(&at.value);
                    }
                    w.unknown_attr(at);
                }
                w.close_start();
                return;
            }
        }
    }
}

fn close_alternate(w: &mut Writer, a: &Alternate) {
    w.end(if a.chosen_fallback {
        "mc:Fallback"
    } else {
        "mc:Choice"
    });
    let after = a
        .branches
        .iter()
        .position(Option::is_none)
        .map_or(a.branches.len(), |i| i + 1);
    for o in a.branches[after..].iter().flatten() {
        w.opaque(o);
    }
    w.end("mc:AlternateContent");
}
