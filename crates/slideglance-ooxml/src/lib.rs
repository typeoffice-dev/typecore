//! The runtime schema-bound OOXML types read and write themselves with.
//!
//! A type declares the XSD row each field holds (`#[ooxml(...)]`), and
//! `slideglance-ooxml-derive` turns those declarations into an [`Element`]
//! implementation and a [`TypeBinding`] table. Content no field declares is kept
//! as an [`Opaque`] fragment at its position, a child order that differs from the
//! schema's is kept in [`Unknown::order`], and a required value the input lacks is
//! read as absent and reported by [`Element::missing_required`], so reading and
//! writing loses nothing.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fmt;

use quick_xml::events::{BytesStart, Event};

mod declarations;
mod namespaces;
pub mod value;

pub use namespaces::NAMESPACES;
pub use value::{Angle, Emu, FontSize, Measure, Percent, Value};

/// The markup compatibility namespace (ECMA-376 Part 3).
pub const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The namespace URI of a prefix in [`NAMESPACES`].
pub fn uri_of(prefix: &str) -> Option<&'static str> {
    NAMESPACES
        .binary_search_by(|(p, _)| (*p).cmp(prefix))
        .ok()
        .map(|i| NAMESPACES[i].1)
}

/// A failure to read a fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError(pub String);

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ReadError {}

fn err(m: impl Into<String>) -> ReadError {
    ReadError(m.into())
}

/// An attribute as read: namespace URI (empty for none), local name, the source's
/// qualified name and the unescaped value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub uri: String,
    pub local: String,
    pub qname: String,
    pub value: String,
}

/// A start tag as read.
#[derive(Debug, Clone)]
pub struct Start {
    pub uri: String,
    pub local: String,
    pub attrs: Vec<Attr>,
    pub empty: bool,
    pos: usize,
    scope: Vec<(String, String)>,
}

/// One item of an element's content.
pub enum Item {
    Start(Start),
    Text(String),
    End,
}

/// A namespace-resolving pull reader over a part's or a fragment's bytes.
pub struct Reader<'a> {
    input: &'a [u8],
    inner: quick_xml::Reader<&'a [u8]>,
    scopes: Vec<Vec<(String, String)>>,
    understood: Vec<String>,
}

impl<'a> Reader<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        // A byte order mark is not part of the document; leaving it in would offset
        // every captured fragment by its length.
        let input = input
            .strip_prefix(b"\xEF\xBB\xBF".as_slice())
            .unwrap_or(input);
        let mut inner = quick_xml::Reader::from_reader(input);
        inner.config_mut().trim_text(false);
        Reader {
            input,
            inner,
            scopes: Vec::new(),
            understood: Vec::new(),
        }
    }

    /// A reader that types an `mc:Choice` whose required namespaces are all among
    /// `prefixes` (resolved through [`NAMESPACES`]).
    pub fn understanding(input: &'a [u8], prefixes: &[&str]) -> Self {
        Self::understanding_with(input, prefixes, &[])
    }

    /// A reader that types an `mc:Choice` whose required namespaces are all among
    /// `prefixes` (resolved through [`NAMESPACES`]) or `uris`, namespaces the table does
    /// not name.
    pub fn understanding_with(input: &'a [u8], prefixes: &[&str], uris: &[&str]) -> Self {
        let mut r = Reader::new(input);
        r.understood = prefixes
            .iter()
            .filter_map(|p| uri_of(p))
            .chain(uris.iter().copied())
            .map(str::to_string)
            .collect();
        r
    }

    /// A reader over a branch of this reader's input, understanding the same namespaces.
    pub fn branch<'b>(&self, input: &'b [u8]) -> Reader<'b> {
        let mut r = Reader::new(input);
        r.understood = self.understood.clone();
        r
    }

    /// Reads an `mc:AlternateContent` element whose start tag was just read.
    pub fn alternate(&mut self, start: &Start) -> Result<AlternateRead, ReadError> {
        let mut branches = Vec::new();
        if !start.empty {
            loop {
                match self.next_item()? {
                    Item::End => break,
                    Item::Text(_) => {}
                    Item::Start(s) => {
                        let is_choice = s.uri == MC && s.local == "Choice";
                        let is_fallback = s.uri == MC && s.local == "Fallback";
                        let understood = is_fallback
                            || is_choice
                                && s.attrs
                                    .iter()
                                    .find(|a| a.local == "Requires" && a.uri.is_empty())
                                    .is_some_and(|a| {
                                        a.value.split_whitespace().all(|p| {
                                            self.lookup(p)
                                                .is_some_and(|u| self.understood.contains(&u))
                                        })
                                    });
                        let local = s.local.clone();
                        let attrs = s.attrs.clone();
                        let namespaces = if understood && is_choice {
                            self.undeclared_requirements(&s)
                        } else {
                            Vec::new()
                        };
                        let raw = self.capture(&s)?;
                        let children = if understood {
                            top_level_children(&raw.xml)?
                        } else {
                            Vec::new()
                        };
                        branches.push(Branch {
                            attrs,
                            raw,
                            understood,
                            children,
                            fallback: local == "Fallback",
                            namespaces,
                        });
                    }
                }
            }
        }
        let end = self.inner.buffer_position() as usize;
        let whole = Opaque::with_scope(
            &String::from_utf8_lossy(&self.input[start.pos..end]),
            &start.scope,
        );
        Ok(AlternateRead {
            attrs: start.attrs.clone(),
            branches,
            whole,
        })
    }

    /// Each prefix the `mc:Choice` started by `s` requires that [`NAMESPACES`] does not
    /// name, with the URI in scope for it: the declarations writing the branch back needs.
    fn undeclared_requirements(&self, s: &Start) -> Vec<(String, String)> {
        s.attrs
            .iter()
            .find(|a| a.local == "Requires" && a.uri.is_empty())
            .map(|a| {
                a.value
                    .split_whitespace()
                    .filter(|p| uri_of(p).is_none())
                    .filter_map(|p| Some((p.to_string(), self.lookup(p)?)))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn lookup(&self, prefix: &str) -> Option<String> {
        if prefix == "xml" {
            return Some("http://www.w3.org/XML/1998/namespace".into());
        }
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(p, _)| p == prefix)
            .map(|(_, u)| u.clone())
    }

    fn in_scope(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for (p, u) in self.scopes.iter().flatten() {
            out.retain(|(q, _)| q != p);
            out.push((p.clone(), u.clone()));
        }
        out
    }

    fn start(&mut self, s: &BytesStart<'_>, empty: bool, pos: usize) -> Result<Start, ReadError> {
        let mut decls = Vec::new();
        let mut raw = Vec::new();
        for a in s.attributes().with_checks(false) {
            let a = a.map_err(|e| err(e.to_string()))?;
            let key = String::from_utf8_lossy(a.key.as_ref()).into_owned();
            let value = a
                .unescape_value()
                .map_err(|e| err(e.to_string()))?
                .into_owned();
            if key == "xmlns" {
                decls.push((String::new(), value));
            } else if let Some(p) = key.strip_prefix("xmlns:") {
                decls.push((p.to_string(), value));
            } else {
                raw.push((key, value));
            }
        }
        self.scopes.push(decls);
        let scope = self.in_scope();
        let name = String::from_utf8_lossy(s.name().as_ref()).into_owned();
        let (prefix, local) = match name.split_once(':') {
            Some((p, l)) => (p.to_string(), l.to_string()),
            None => (String::new(), name.clone()),
        };
        let uri = match self.lookup(&prefix) {
            Some(u) => u,
            None if prefix.is_empty() => String::new(),
            None => return Err(err(format!("undeclared prefix in <{name}>"))),
        };
        let mut attrs = Vec::new();
        for (qname, value) in raw {
            let (uri, local) = match qname.split_once(':') {
                Some((p, l)) => (
                    self.lookup(p)
                        .ok_or_else(|| err(format!("undeclared prefix in @{qname}")))?,
                    l.to_string(),
                ),
                None => (String::new(), qname.clone()),
            };
            attrs.push(Attr {
                uri,
                local,
                qname,
                value,
            });
        }
        if empty {
            self.scopes.pop();
        }
        Ok(Start {
            uri,
            local,
            attrs,
            empty,
            pos,
            scope,
        })
    }

    /// Reads the root start tag.
    pub fn root(&mut self) -> Result<Start, ReadError> {
        loop {
            let pos = self.inner.buffer_position() as usize;
            match self.inner.read_event().map_err(|e| err(e.to_string()))? {
                Event::Start(s) => return self.start(&s, false, pos),
                Event::Empty(s) => return self.start(&s, true, pos),
                Event::Eof => return Err(err("no root element")),
                _ => {}
            }
        }
    }

    /// The next item inside the element whose start tag was read last at this level.
    pub fn next_item(&mut self) -> Result<Item, ReadError> {
        loop {
            let pos = self.inner.buffer_position() as usize;
            match self.inner.read_event().map_err(|e| err(e.to_string()))? {
                Event::Start(s) => return Ok(Item::Start(self.start(&s, false, pos)?)),
                Event::Empty(s) => return Ok(Item::Start(self.start(&s, true, pos)?)),
                Event::End(_) => {
                    self.scopes.pop();
                    return Ok(Item::End);
                }
                Event::Text(t) => {
                    return Ok(Item::Text(
                        t.unescape().map_err(|e| err(e.to_string()))?.into_owned(),
                    ));
                }
                Event::CData(c) => {
                    return Ok(Item::Text(
                        String::from_utf8_lossy(&c.into_inner()).into_owned(),
                    ));
                }
                Event::Eof => return Err(err("unexpected end of input")),
                _ => {}
            }
        }
    }

    /// Reads the text content of a simple-content element up to its end tag.
    pub fn text(&mut self, start: &Start) -> Result<String, ReadError> {
        if start.empty {
            return Ok(String::new());
        }
        let mut out = String::new();
        loop {
            match self.next_item()? {
                Item::Text(t) => out.push_str(&t),
                Item::End => return Ok(out),
                Item::Start(s) => {
                    return Err(err(format!("element <{}> inside simple content", s.local)));
                }
            }
        }
    }

    /// Skips the rest of the element `start` opened and returns it as an opaque fragment.
    pub fn capture(&mut self, start: &Start) -> Result<Opaque, ReadError> {
        let end = if start.empty {
            self.inner.buffer_position() as usize
        } else {
            let mut depth = 0usize;
            loop {
                match self.inner.read_event().map_err(|e| err(e.to_string()))? {
                    Event::Start(_) => depth += 1,
                    Event::End(_) if depth == 0 => break,
                    Event::End(_) => depth -= 1,
                    Event::Eof => return Err(err("unexpected end of input")),
                    _ => {}
                }
            }
            self.scopes.pop();
            self.inner.buffer_position() as usize
        };
        let raw = String::from_utf8_lossy(&self.input[start.pos..end]).into_owned();
        Ok(Opaque::with_scope(&raw, &start.scope))
    }
}

/// One `mc:Choice` or `mc:Fallback` as read.
#[derive(Debug, Clone)]
pub struct Branch {
    pub attrs: Vec<Attr>,
    pub raw: Opaque,
    /// An `mc:Choice` whose required namespaces the reader understands.
    pub understood: bool,
    /// The namespace URI and local name of each child of an understood branch.
    pub children: Vec<(String, String)>,
    /// An `mc:Fallback` rather than an `mc:Choice`.
    pub fallback: bool,
    /// For an understood `mc:Choice`, each required prefix [`NAMESPACES`] does not name,
    /// with the URI the input declares for it.
    pub namespaces: Vec<(String, String)>,
}

/// An `mc:AlternateContent` as read: its branches and the whole element.
#[derive(Debug, Clone)]
pub struct AlternateRead {
    pub attrs: Vec<Attr>,
    pub branches: Vec<Branch>,
    pub whole: Opaque,
}

impl AlternateRead {
    /// The branch markup compatibility selects (ECMA-376 Part 3): the first
    /// `mc:Choice` whose required namespaces are understood, else the `mc:Fallback`;
    /// `None` when that branch holds an element `declares` does not accept.
    pub fn choose(&self, declares: impl Fn(&str, &str) -> bool) -> Option<usize> {
        let selected = self
            .branches
            .iter()
            .position(|b| b.understood && !b.fallback)
            .or_else(|| self.branches.iter().position(|b| b.fallback))?;
        let b = &self.branches[selected];
        (!b.children.is_empty() && b.children.iter().all(|(u, l)| declares(u, l)))
            .then_some(selected)
    }
}

/// An `mc:AlternateContent` whose chosen branch was read into its parent's fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternate {
    /// Where in the parent's declared children the chosen branch's children start.
    pub at: usize,
    /// How many declared children the chosen branch holds.
    pub count: usize,
    /// The `mc:AlternateContent` element's attributes.
    pub attrs: Vec<Attr>,
    /// Every branch in order: `None` stands for the chosen one, written from the
    /// parent's fields; the others are kept as read.
    pub branches: Vec<Option<Opaque>>,
    /// The chosen branch element's attributes.
    pub chosen_attrs: Vec<Attr>,
    /// The namespaces the chosen `mc:Choice` requires that [`NAMESPACES`] does not name,
    /// as `(prefix, uri)`: the branch declares them itself when written, since the part's
    /// root declares only the table's.
    pub chosen_namespaces: Vec<(String, String)>,
    /// Whether the chosen branch is the `mc:Fallback`.
    pub chosen_fallback: bool,
}

impl Alternate {
    pub fn new(read: &AlternateRead, chosen: usize, at: usize, count: usize) -> Self {
        Alternate {
            at,
            count,
            attrs: read.attrs.clone(),
            branches: read
                .branches
                .iter()
                .enumerate()
                .map(|(i, b)| (i != chosen).then(|| b.raw.clone()))
                .collect(),
            chosen_attrs: read.branches[chosen].attrs.clone(),
            chosen_namespaces: read.branches[chosen].namespaces.clone(),
            chosen_fallback: read.branches[chosen].fallback,
        }
    }
}

fn top_level_children(xml: &str) -> Result<Vec<(String, String)>, ReadError> {
    let mut r = Reader::new(xml.as_bytes());
    let root = r.root()?;
    let mut out = Vec::new();
    if root.empty {
        return Ok(out);
    }
    loop {
        match r.next_item()? {
            Item::End => return Ok(out),
            Item::Text(_) => {}
            Item::Start(s) => {
                out.push((s.uri.clone(), s.local.clone()));
                r.capture(&s)?;
            }
        }
    }
}

/// XML the model does not type, kept byte for byte with the namespace declarations
/// in scope where it was read, so it means the same wherever it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opaque {
    pub xml: String,
}

impl Opaque {
    fn with_scope(raw: &str, scope: &[(String, String)]) -> Self {
        let name_end = raw[1..]
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .map_or(raw.len(), |i| i + 1);
        let tag_end = raw.find('>').unwrap_or(raw.len());
        let used = used_prefixes(raw);
        let mut decls = String::new();
        // In prefix order, so a fragment reads the same whatever order the declarations
        // in scope were made in (the written root makes them in prefix order).
        let mut scope: Vec<&(String, String)> = scope.iter().collect();
        scope.sort();
        for (p, u) in scope {
            // Only the prefixes the fragment uses, so a fragment declares the same
            // namespaces however often it is written and read again.
            if !p.is_empty() && !used.contains(p.as_str()) {
                continue;
            }
            let attr = if p.is_empty() {
                "xmlns".to_string()
            } else {
                format!("xmlns:{p}")
            };
            if !raw[..tag_end].contains(&format!("{attr}=")) {
                decls.push_str(&format!(" {attr}=\"{}\"", escape_attr(u)));
            }
        }
        Opaque {
            xml: format!("{}{}{}", &raw[..name_end], decls, &raw[name_end..]),
        }
    }
}

/// The prefixes `xml` uses: before a colon in a name or a qualified value, and in the
/// prefix lists of the markup compatibility attributes.
fn used_prefixes(xml: &str) -> BTreeSet<&str> {
    let name_char = |c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == '.';
    let mut out = BTreeSet::new();
    for (i, _) in xml.match_indices(':') {
        let start = xml[..i]
            .char_indices()
            .rev()
            .take_while(|(_, c)| name_char(*c))
            .last()
            .map_or(i, |(j, _)| j);
        if start < i {
            out.insert(&xml[start..i]);
        }
    }
    for attr in [
        "Ignorable=\"",
        "Requires=\"",
        "ProcessContent=\"",
        "MustUnderstand=\"",
        "PreserveElements=\"",
        "PreserveAttributes=\"",
    ] {
        for part in xml.split(attr).skip(1) {
            let value = part.split('"').next().unwrap_or_default();
            out.extend(
                value
                    .split_whitespace()
                    .map(|t| t.split(':').next().unwrap_or(t)),
            );
        }
    }
    out
}

/// What a type did not declare, and how its children were ordered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unknown {
    /// Attributes no field declares.
    pub attrs: Vec<Attr>,
    /// Child elements no field declares, each with the number of declared children
    /// read before it.
    pub children: Vec<(usize, Opaque)>,
    /// The declared field index of every declared child in the order read, kept only
    /// when that order differs from the schema's or alternate content needs it;
    /// empty means schema order.
    pub order: Vec<u16>,
    /// The `mc:AlternateContent` elements whose chosen branch was read into fields.
    pub alternates: Vec<Alternate>,
    /// Whitespace an element with no child elements held, kept so it is written back.
    pub whitespace: Option<String>,
    /// Why a declared attribute's value was not read; the attribute itself is kept in
    /// `attrs` as read.
    pub rejected: Vec<String>,
}

/// The writer every element writes itself into.
#[derive(Default)]
pub struct Writer {
    /// The XML written so far; `deferred` holds spans into it.
    pub out: String,
    used: BTreeSet<String>,
    root_at: Option<usize>,
    ignorable: Vec<String>,
    /// The namespace declarations each open element writes itself, innermost last;
    /// the root's declarations, made in [`Writer::finish`], are not among them.
    scopes: Vec<Vec<(String, String)>>,
    /// Declarations in opaque fragments that [`Writer::finish`] removes when the root
    /// declares their prefix: each as its span in `out` and its prefix.
    deferred: Vec<(usize, usize, String)>,
}

impl Writer {
    fn note(&mut self, qname: &str) {
        if let Some((p, _)) = qname.split_once(':')
            && p != "xml"
            && p != "xmlns"
            && !self.used.contains(p)
        {
            self.used.insert(p.to_string());
        }
    }

    pub fn open(&mut self, name: &str) {
        self.note(name);
        self.out.push('<');
        self.out.push_str(name);
        if self.root_at.is_none() {
            self.root_at = Some(self.out.len());
        }
        self.scopes.push(Vec::new());
    }

    /// Records a declaration the open element writes itself.
    fn bind(&mut self, prefix: &str, uri: &str) {
        if let Some(frame) = self.scopes.last_mut() {
            frame.push((prefix.to_string(), uri.to_string()));
        }
    }

    pub fn attr(&mut self, name: &str, value: &str) {
        if name == "xmlns" {
            self.bind("", value);
        } else if let Some(p) = name.strip_prefix("xmlns:") {
            self.bind(p, value);
        }
        self.note(name);
        self.out
            .push_str(&format!(" {name}=\"{}\"", escape_attr(value)));
    }

    pub fn unknown_attr(&mut self, a: &Attr) {
        if let Some((p, _)) = a.qname.split_once(':') {
            if p != "xml" && uri_of(p) != Some(a.uri.as_str()) {
                self.out
                    .push_str(&format!(" xmlns:{p}=\"{}\"", escape_attr(&a.uri)));
                self.bind(p, &a.uri);
            } else if p != "xml" {
                self.note(&a.qname);
            }
        }
        if a.uri == "http://schemas.openxmlformats.org/markup-compatibility/2006"
            && a.local == "Ignorable"
        {
            self.ignorable
                .extend(a.value.split_whitespace().map(str::to_string));
        }
        self.out
            .push_str(&format!(" {}=\"{}\"", a.qname, escape_attr(&a.value)));
    }

    /// Notes the prefixes an attribute value names, such as `mc:Choice/@Requires`,
    /// so the root declares them.
    pub fn note_prefixes(&mut self, value: &str) {
        for p in value.split_whitespace() {
            self.used.insert(p.to_string());
        }
    }

    pub fn close_start(&mut self) {
        self.out.push('>');
    }

    pub fn close_empty(&mut self) {
        self.out.push_str("/>");
        self.scopes.pop();
    }

    pub fn end(&mut self, name: &str) {
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push('>');
        self.scopes.pop();
    }

    pub fn text(&mut self, t: &str) {
        for c in t.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                c => self.out.push(c),
            }
        }
    }

    /// Writes an opaque fragment without the namespace declarations already in scope
    /// where it lands; [`Writer::finish`] removes the ones the root makes.
    pub fn opaque(&mut self, o: &Opaque) {
        if !o.xml.contains("xmlns") {
            self.out.push_str(&o.xml);
            return;
        }
        match declarations::elide(&o.xml, &self.scopes) {
            Ok(e) => {
                let base = self.out.len();
                self.deferred.extend(
                    e.deferred
                        .into_iter()
                        .map(|(s, t, p)| (base + s, base + t, p)),
                );
                self.out.push_str(&e.xml);
            }
            // A fragment this reader cannot tokenize is written as captured, which
            // means the same with its declarations repeated.
            Err(_) => self.out.push_str(&o.xml),
        }
    }

    /// Writes a simple-content element.
    pub fn simple(&mut self, name: &str, text: &str) {
        self.open(name);
        if text.is_empty() {
            self.close_empty();
        } else {
            self.close_start();
            self.text(text);
            self.end(name);
        }
    }

    /// A writer for one child, whose output and namespaces join this one's.
    pub fn child(&self) -> Writer {
        Writer {
            out: String::new(),
            used: BTreeSet::new(),
            root_at: Some(0),
            ignorable: Vec::new(),
            scopes: self.scopes.clone(),
            deferred: Vec::new(),
        }
    }

    /// Appends a child writer's output.
    pub fn join(&mut self, other: Writer) {
        let base = self.out.len();
        self.deferred.extend(
            other
                .deferred
                .into_iter()
                .map(|(s, t, p)| (base + s, base + t, p)),
        );
        self.out.push_str(&other.out);
        self.used.extend(other.used);
        self.ignorable.extend(other.ignorable);
    }

    /// The written XML with the namespaces it uses declared on its root, and without
    /// the declarations in opaque fragments that repeat one of the root's.
    pub fn finish(mut self) -> String {
        let mut needed = self.used.clone();
        needed.extend(self.ignorable.iter().cloned());
        needed.retain(|p| uri_of(p).is_some());
        let Some(at) = self.root_at else {
            return self.out;
        };
        // Every span lies after the root's name, so removing them from the last one
        // back keeps both the earlier spans and `at` where they are.
        self.deferred.sort_by_key(|(s, _, _)| Reverse(*s));
        for (s, t, p) in &self.deferred {
            if needed.contains(p) {
                self.out.replace_range(*s..*t, "");
            }
        }
        let mut decls = String::new();
        for p in needed {
            if let Some(u) = uri_of(&p) {
                decls.push_str(&format!(" xmlns:{p}=\"{u}\""));
            }
        }
        self.out.insert_str(at, &decls);
        self.out
    }
}

fn escape_attr(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
        .replace('\r', "&#13;")
}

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

/// Writes `value` as a root named `name`, declaring the namespaces it uses.
pub fn write_fragment<T: Element>(value: &T, name: &str) -> String {
    let mut w = Writer::default();
    value.write(&mut w, name);
    w.finish()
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

/// What a declared field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Attribute,
    Child,
    Choice,
    /// The element's own text content.
    Text,
}

/// One field's binding: the Rust field, the row it holds, whether the schema
/// requires it, for a choice the binding of the choice enum, for a child element
/// the binding of its type, and for a value the Rust type that holds it.
#[derive(Debug, Clone, Copy)]
pub struct FieldBinding {
    pub field: &'static str,
    pub kind: FieldKind,
    pub xml: &'static str,
    pub required: bool,
    pub choice: Option<fn() -> ChoiceBinding>,
    pub element: Option<fn() -> TypeBinding>,
    /// The value's Rust type (`bool`, `units::Emu`, a token enum's name); empty for an
    /// element or a choice.
    pub value: &'static str,
    /// Whether the field holds any number of elements (a `Vec`) rather than one.
    pub many: bool,
}

/// A struct's binding to a complex type.
#[derive(Debug, Clone, Copy)]
pub struct TypeBinding {
    pub rust: &'static str,
    pub ct: &'static str,
    pub fields: &'static [FieldBinding],
}

/// A choice enum's variants and the element each reads.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceBinding {
    pub rust: &'static str,
    pub variants: &'static [ChoiceVariant],
}

/// One variant of a choice enum: the element it reads and what that element holds,
/// a type's binding or, for a simple element, the value's Rust type.
#[derive(Debug, Clone, Copy)]
pub struct ChoiceVariant {
    pub variant: &'static str,
    pub xml: &'static str,
    pub element: Option<fn() -> TypeBinding>,
    pub value: &'static str,
}

/// A token enum's binding to a simple type.
#[derive(Debug, Clone, Copy)]
pub struct TokenBinding {
    pub rust: &'static str,
    pub st: &'static str,
    pub tokens: &'static [&'static str],
}

/// The binding of a union or list simple type's value: its member types in schema order
/// (or its item type), so a token it holds is the row of the member that lists it.
#[derive(Debug, Clone, Copy)]
pub struct UnionBinding {
    pub rust: &'static str,
    pub st: &'static str,
    pub members: &'static [UnionMember],
    /// Whether the value is a whitespace-separated list of its item type.
    pub list: bool,
}

/// One member type of a union.
#[derive(Debug, Clone, Copy)]
pub enum UnionMember {
    /// A token enum.
    Token(TokenBinding),
    /// Any other value, by the Rust type that holds it (`i64`, `String`, ...).
    Value(&'static str),
}

/// A choice enum the derive gave a binding table.
pub trait BoundChoice {
    fn binding() -> ChoiceBinding;
}

/// A type the derive gave a binding table.
pub trait Bound {
    fn binding() -> TypeBinding;
}

impl<T: Bound> Bound for Box<T> {
    fn binding() -> TypeBinding {
        T::binding()
    }
}

/// Declares an enum whose variants are the tokens of one simple type, with an
/// `Unknown` variant that keeps a token the schema does not list.
#[macro_export]
macro_rules! token_enum {
    ($name:ident, $st:literal, { $($variant:ident => $token:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub enum $name { $($variant,)+ Unknown(String) }

        impl $name {
            pub const BINDING: $crate::TokenBinding = $crate::TokenBinding { rust: stringify!($name), st: $st, tokens: &[$($token),+] };

            /// The variant of a token the simple type lists, or `None` for any other text.
            pub fn from_token(s: &str) -> Option<Self> {
                match s { $($token => Some(Self::$variant),)+ _ => None }
            }
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                Ok(match s { $($token => Self::$variant,)+ other => Self::Unknown(other.to_string()) })
            }
            fn format(&self) -> String {
                match self { $(Self::$variant => $token.to_string(),)+ Self::Unknown(s) => s.clone() }
            }
        }
    };
}

/// Declares the value of a union simple type: one variant per member type, in the
/// schema's member order, and `Unknown` for text no member accepts. Reading takes the
/// first member that accepts the text (XML Schema Part 2, 2.5.1.3): a `token` member
/// accepts only the tokens it lists, a `value` member whatever its `Value` parses.
/// Writing gives the member's own form, so a token reads back as itself.
#[macro_export]
macro_rules! union_value {
    ($name:ident, $st:literal, { $($kind:ident $variant:ident($ty:ty)),+ $(,)? }) => {
        #[derive(Debug, Clone, PartialEq)]
        pub enum $name { $($variant($ty),)+ Unknown(String) }

        impl $name {
            pub const BINDING: $crate::UnionBinding = $crate::UnionBinding {
                rust: stringify!($name),
                st: $st,
                members: &[$($crate::union_value!(@member $kind $ty)),+],
                list: false,
            };
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                $(if let Some(v) = $crate::union_value!(@try $kind $ty, s) {
                    return Ok(Self::$variant(v));
                })+
                Ok(Self::Unknown(s.to_string()))
            }
            fn format(&self) -> String {
                match self { $(Self::$variant(v) => $crate::Value::format(v),)+ Self::Unknown(s) => s.clone() }
            }
        }
    };
    (@member token $ty:ty) => { $crate::UnionMember::Token(<$ty>::BINDING) };
    (@member value $ty:ty) => { $crate::UnionMember::Value(stringify!($ty)) };
    (@try token $ty:ty, $s:expr) => { <$ty>::from_token($s) };
    (@try value $ty:ty, $s:expr) => { <$ty as $crate::Value>::parse($s).ok() };
}

/// Declares the value of a list simple type whose items are a token enum's tokens: the
/// items in order, separated by single spaces when written.
#[macro_export]
macro_rules! token_list {
    ($name:ident, $st:literal, $item:ty) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
        pub struct $name(pub Vec<$item>);

        impl $name {
            pub const BINDING: $crate::UnionBinding = $crate::UnionBinding {
                rust: stringify!($name),
                st: $st,
                members: &[$crate::UnionMember::Token(<$item>::BINDING)],
                list: true,
            };
        }

        impl $crate::Value for $name {
            fn parse(s: &str) -> Result<Self, String> {
                s.split_whitespace()
                    .map(<$item as $crate::Value>::parse)
                    .collect::<Result<Vec<_>, _>>()
                    .map($name)
            }
            fn format(&self) -> String {
                self.0
                    .iter()
                    .map($crate::Value::format)
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prefix_table_is_sorted_so_lookup_finds_every_prefix() {
        assert!(NAMESPACES.windows(2).all(|w| w[0].0 < w[1].0));
        for (p, u) in NAMESPACES {
            assert_eq!(uri_of(p), Some(*u));
        }
        assert_eq!(
            uri_of("a"),
            Some("http://schemas.openxmlformats.org/drawingml/2006/main")
        );
        assert_eq!(uri_of("nope"), None);
    }

    #[test]
    fn an_opaque_fragment_carries_the_declarations_in_scope() {
        let xml = br#"<a:root xmlns:a="urn:a" xmlns:b="urn:b"><b:x v="1"/></a:root>"#;
        let mut r = Reader::new(xml);
        let _root = r.root().unwrap();
        let Item::Start(s) = r.next_item().unwrap() else {
            panic!("expected a child")
        };
        let o = r.capture(&s).unwrap();
        assert!(o.xml.starts_with("<b:x"));
        assert!(o.xml.contains(r#"xmlns:b="urn:b""#));
    }

    #[test]
    fn an_opaque_fragment_declares_only_the_prefixes_it_uses() {
        let xml = br#"<a:root xmlns:a="urn:a" xmlns:b="urn:b" xmlns:c="urn:c" xmlns:mc="urn:mc" xmlns:d="urn:d"><b:x mc:Ignorable="d" v="c:qname"/></a:root>"#;
        let mut r = Reader::new(xml);
        let _root = r.root().unwrap();
        let Item::Start(s) = r.next_item().unwrap() else {
            panic!("expected a child")
        };
        let o = r.capture(&s).unwrap();
        for used in ["b", "c", "mc", "d"] {
            assert!(
                o.xml.contains(&format!("xmlns:{used}=")),
                "{used} in {}",
                o.xml
            );
        }
        assert!(!o.xml.contains("xmlns:a="), "{}", o.xml);
    }

    #[test]
    fn the_root_declares_only_the_namespaces_written() {
        let mut w = Writer::default();
        w.open("p:txBody");
        w.close_start();
        let mut c = w.child();
        c.simple("a:t", "x");
        w.join(c);
        w.end("p:txBody");
        let out = w.finish();
        assert!(out.contains("xmlns:a="));
        assert!(out.contains("xmlns:p="));
        assert!(!out.contains("xmlns:c="));
    }

    #[test]
    fn a_recorded_order_is_restored_only_when_it_names_the_children_present() {
        let items = |n: &[&str]| -> Vec<Vec<Writer>> {
            n.iter()
                .map(|s| {
                    let mut w = Writer::default();
                    w.out.push_str(s);
                    vec![w]
                })
                .collect()
        };
        let mut w = Writer::default();
        assemble(&mut w, items(&["A", "B"]), &[1, 0], &[], &[]);
        assert_eq!(w.out, "BA");
        let mut w = Writer::default();
        assemble(&mut w, items(&["A", "B"]), &[1, 1], &[], &[]);
        assert_eq!(w.out, "AB");
    }
}

#[cfg(test)]
mod union_tests {
    use crate::Value;
    use crate::value::XsdBoolean;

    crate::token_enum!(Side, "t:ST_Side", { L => "l", Ctr => "ctr" });
    crate::token_enum!(Vertical, "t:ST_Vertical", { T => "t", Ctr => "ctr" });
    crate::union_value!(Param, "t:ST_Param", {
        token Side(Side),
        token Vertical(Vertical),
        value Integer(i64),
        value Boolean(XsdBoolean),
        value String(String),
    });
    crate::union_value!(Tokens, "t:ST_Tokens", { token Side(Side), token Vertical(Vertical) });
    crate::token_list!(Sides, "t:ST_Sides", Side);

    #[test]
    fn a_union_reads_the_first_member_that_accepts_the_text() {
        assert_eq!(Param::parse("ctr"), Ok(Param::Side(Side::Ctr)));
        assert_eq!(Param::parse("t"), Ok(Param::Vertical(Vertical::T)));
        assert_eq!(Param::parse("12"), Ok(Param::Integer(12)));
        assert_eq!(Param::parse("1"), Ok(Param::Integer(1)));
        assert_eq!(Param::parse("x"), Ok(Param::String("x".into())));
        assert_eq!(Tokens::parse("x"), Ok(Tokens::Unknown("x".into())));
    }

    #[test]
    fn a_union_writes_back_every_lexical_form_it_read() {
        for text in ["ctr", "t", "l", "12", "true", "false", "x"] {
            assert_eq!(Param::parse(text).map(|v| v.format()), Ok(text.to_string()));
        }
        assert_eq!(
            Tokens::parse("zz").map(|v| v.format()),
            Ok("zz".to_string())
        );
    }

    #[test]
    fn a_union_names_the_token_enums_among_its_members() {
        let members: Vec<String> = Param::BINDING
            .members
            .iter()
            .map(|m| match m {
                crate::UnionMember::Token(t) => t.st.to_string(),
                crate::UnionMember::Value(v) => v.to_string(),
            })
            .collect();
        assert_eq!(
            members,
            ["t:ST_Side", "t:ST_Vertical", "i64", "XsdBoolean", "String"]
        );
        const { assert!(!Param::BINDING.list) };
        assert_eq!(Tokens::BINDING.members.len(), 2);
    }

    #[test]
    fn a_twips_measure_reads_a_universal_measure_as_twentieths_of_a_point() {
        use crate::value::Twips;
        assert_eq!(Twips::parse("1in"), Ok(Twips(1440)));
        assert_eq!(Twips::parse("1pt"), Ok(Twips(20)));
        assert_eq!(Twips::parse("2.54cm"), Ok(Twips(1440)));
        assert_eq!(
            Twips::parse("720").map(|t| t.format()),
            Ok("720".to_string())
        );
    }

    #[test]
    fn a_token_list_reads_and_writes_each_item() {
        let v = Sides::parse(" l  ctr ").unwrap();
        assert_eq!(v, Sides(vec![Side::L, Side::Ctr]));
        assert_eq!(v.format(), "l ctr");
        const { assert!(Sides::BINDING.list) };
    }
}

#[cfg(test)]
mod bom_tests {
    use super::*;

    #[test]
    fn a_fragment_captured_after_a_byte_order_mark_starts_at_its_own_tag() {
        let xml = "\u{feff}<a:root xmlns:a=\"urn:a\"><a:x v=\"1\"/></a:root>";
        let mut r = Reader::new(xml.as_bytes());
        let _root = r.root().unwrap();
        let Item::Start(s) = r.next_item().unwrap() else {
            panic!("expected a child")
        };
        let o = r.capture(&s).unwrap();
        assert!(o.xml.starts_with("<a:x"), "{}", o.xml);
    }
}
