//! The pull reader over an element and its children.

use std::borrow::Cow;
use std::mem;

use quick_xml::escape::EscapeError;
use quick_xml::events::BytesRef;
use quick_xml::events::attributes::Attribute;

use super::scopes::{Declaration, Scopes};
use super::*;

/// The error of a fragment that is malformed.
pub(super) fn err(m: impl Into<String>) -> ReadError {
    refused(ReadFailure::Malformed, m)
}

/// The error of a fragment not read for `failure`.
pub(super) fn refused(failure: ReadFailure, m: impl Into<String>) -> ReadError {
    ReadError {
        failure,
        message: m.into(),
    }
}

/// The namespace the prefix `xml` is bound to without a declaration.
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// How many times its own bytes a part may have repeated in what is kept of it as written: a
/// fragment is kept with the namespace declarations it stands on, each time with their whole
/// names.
const REPEATED: usize = 16;

/// The text a general reference (`&name;`, `&#n;`, `&#xh;`) stands for: the character of a
/// character reference or one of the five predefined entities; `None` for any other name,
/// which no OOXML part declares.
pub fn reference_text(r: &BytesRef<'_>) -> Result<Option<String>, quick_xml::Error> {
    if let Some(ch) = r.resolve_char_ref()? {
        return Ok(Some(ch.to_string()));
    }
    Ok(quick_xml::escape::resolve_predefined_entity(r).map(str::to_string))
}

/// An attribute's value with its references resolved and its white space as written: the
/// value the parts were read with before quick-xml normalised attribute values.
pub fn attribute_value<'v>(a: &'v Attribute<'_>) -> Result<Cow<'v, str>, EscapeError> {
    quick_xml::escape::unescape(&a.value)
}

/// An attribute as read: namespace URI (empty for none), local name, the source's
/// qualified name and the unescaped value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    /// Shared by every attribute read under the same declaration.
    pub uri: Arc<str>,
    pub local: String,
    pub qname: String,
    pub value: String,
}

/// A start tag as read.
#[derive(Debug, Clone)]
pub struct Start {
    /// Shared by every element read under the same declaration.
    pub uri: Arc<str>,
    pub local: String,
    pub attrs: Vec<Attr>,
    pub empty: bool,
    /// Where the tag starts in the input.
    pos: usize,
    /// The prefixes the tag declares.
    declares: Vec<Arc<str>>,
}

/// One item of an element's content.
pub enum Item {
    Start(Start),
    Text(String),
    End,
}

/// A place in the input: a tokenizer over what follows `base`.
struct Cursor<'a> {
    tokens: quick_xml::Reader<&'a [u8]>,
    base: usize,
}

impl<'a> Cursor<'a> {
    fn at(input: &'a [u8], base: usize) -> Self {
        let mut tokens = quick_xml::Reader::from_reader(input.get(base..).unwrap_or_default());
        tokens.config_mut().trim_text(false);
        Cursor { tokens, base }
    }

    fn position(&self) -> usize {
        self.base + self.tokens.buffer_position() as usize
    }

    fn event(&mut self) -> Result<Event<'a>, ReadError> {
        self.tokens.read_event().map_err(|e| err(e.to_string()))
    }
}

/// A namespace-resolving pull reader over a part's or a fragment's bytes.
///
/// What it reads is bounded, whatever the bytes hold: elements one inside another
/// ([`MAX_DEPTH`], [`MAX_NESTED`]), declarations in scope ([`MAX_DECLARATIONS`]) and what is
/// kept beyond the bytes themselves. Past a bound reading fails, and the error tells which kind of
/// bound it is ([`ReadFailure`]).
pub struct Reader<'a> {
    input: &'a [u8],
    cursor: Cursor<'a>,
    scopes: Scopes,
    /// The name of no namespace.
    unnamed: Arc<str>,
    /// The bytes of the declarations repeated in what was kept so far.
    repeated: usize,
    understood: Vec<String>,
    /// The codecs of a product's elements at shared positions.
    extensions: Option<&'static ExtensionSet>,
}

impl<'a> Reader<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        // A byte order mark is not part of the document; leaving it in would offset
        // every captured fragment by its length.
        let input = input
            .strip_prefix(b"\xEF\xBB\xBF".as_slice())
            .unwrap_or(input);
        Reader {
            input,
            cursor: Cursor::at(input, 0),
            scopes: Scopes::default(),
            unnamed: Arc::from(""),
            repeated: 0,
            understood: Vec::new(),
            extensions: None,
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

    /// This reader, reading a product's elements at shared positions with `set`'s codecs.
    #[must_use]
    pub fn with_extensions(mut self, set: &'static ExtensionSet) -> Self {
        self.extensions = Some(set);
        self
    }

    /// The codecs of a product's elements at shared positions this reader carries.
    #[must_use]
    pub fn extensions(&self) -> Option<&'static ExtensionSet> {
        self.extensions
    }

    /// Whether every namespace the `mc:Choice` started by `choice` requires is understood.
    pub(super) fn understands(&self, choice: &Start) -> bool {
        required(choice).is_some_and(|mut prefixes| {
            prefixes.all(|p| {
                self.lookup(p)
                    .is_some_and(|uri| self.understood.iter().any(|u| *u == *uri))
            })
        })
    }

    /// Each prefix the `mc:Choice` started by `choice` requires that [`NAMESPACES`] does not
    /// name, with the URI in scope for it: the declarations writing the branch back needs.
    pub(super) fn undeclared_requirements(
        &mut self,
        choice: &Start,
    ) -> Result<Vec<(String, String)>, ReadError> {
        let mut out = Vec::new();
        for prefix in required(choice).into_iter().flatten() {
            if uri_of(prefix).is_some() {
                continue;
            }
            if let Some(uri) = self.lookup(prefix) {
                self.repeat(prefix.len() + uri.len())?;
                out.push((prefix.to_string(), uri.to_string()));
            }
        }
        Ok(out)
    }

    /// Counts `bytes` of declarations repeated beside what the input itself holds.
    fn repeat(&mut self, bytes: usize) -> Result<(), ReadError> {
        self.repeated += bytes;
        match self.repeated > REPEATED * self.input.len() {
            true => Err(refused(
                ReadFailure::TooLarge,
                format!(
                    "what is kept as written repeats more than {REPEATED} times its bytes in \
                     namespace declarations"
                ),
            )),
            false => Ok(()),
        }
    }

    fn lookup(&self, prefix: &str) -> Option<Arc<str>> {
        if prefix == "xml" {
            return Some(Arc::from(XML));
        }
        self.scopes.bound(prefix).cloned()
    }

    fn start(&mut self, s: &BytesStart<'_>, empty: bool, pos: usize) -> Result<Start, ReadError> {
        let mut own: Vec<Declaration> = Vec::new();
        let mut raw = Vec::new();
        for a in s.attributes().with_checks(false) {
            let a = a.map_err(|e| err(e.to_string()))?;
            let key = a.key.as_ref();
            let value = attribute_value(&a).map_err(|e| err(e.to_string()))?;
            if key == "xmlns" {
                own.push((self.unnamed.clone(), Arc::from(&*value)));
            } else if let Some(p) = key.strip_prefix("xmlns:") {
                own.push((Arc::from(p), Arc::from(&*value)));
            } else {
                raw.push((key.to_string(), value.into_owned()));
            }
        }
        let declares = own.iter().map(|(p, _)| p.clone()).collect();
        self.scopes.open(own)?;
        let name = s.name();
        let name = name.as_ref();
        let (prefix, local) = name.split_once(':').unwrap_or(("", name));
        let uri = match self.lookup(prefix) {
            Some(u) => u,
            None if prefix.is_empty() => self.unnamed.clone(),
            None => return Err(err(format!("undeclared prefix in <{name}>"))),
        };
        let mut attrs = Vec::with_capacity(raw.len());
        for (qname, value) in raw {
            let (uri, local) = match qname.split_once(':') {
                Some((p, l)) => {
                    let uri = self
                        .lookup(p)
                        .ok_or_else(|| err(format!("undeclared prefix in @{qname}")))?;
                    // Kept, the attribute is written with a declaration of its own.
                    if uri_of(p) != Some(&*uri) && p != "xml" {
                        self.repeat(p.len() + uri.len())?;
                    }
                    (uri, l.to_string())
                }
                None => (self.unnamed.clone(), qname.clone()),
            };
            attrs.push(Attr {
                uri,
                local,
                qname,
                value,
            });
        }
        // A prefix a markup compatibility attribute names is declared where it stands, even
        // when nothing in the element uses it: the declaration is kept with the attributes
        // when the namespace table does not bind the prefix to the same namespace, so the
        // element is written with it.
        let named: BTreeSet<String> = attrs
            .iter()
            .filter(|a| *a.uri == *MC && MC_PREFIX_LISTS.contains(&a.local.as_str()))
            .flat_map(|a| a.value.split_whitespace())
            .map(|t| t.split(':').next().unwrap_or(t).to_string())
            .collect();
        for p in named {
            if let Some(u) = self.lookup(&p)
                && uri_of(&p) != Some(&*u)
            {
                self.repeat(p.len() + u.len())?;
                attrs.push(Attr {
                    uri: Arc::from(XMLNS),
                    qname: format!("xmlns:{p}"),
                    local: p,
                    value: u.to_string(),
                });
            }
        }
        if empty {
            self.scopes.close();
        }
        Ok(Start {
            uri,
            local: local.to_string(),
            attrs,
            empty,
            pos,
            declares,
        })
    }

    /// Reads the root start tag.
    pub fn root(&mut self) -> Result<Start, ReadError> {
        loop {
            let pos = self.cursor.position();
            match self.cursor.event()? {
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
            let pos = self.cursor.position();
            match self.cursor.event()? {
                Event::Start(s) => return Ok(Item::Start(self.start(&s, false, pos)?)),
                Event::Empty(s) => return Ok(Item::Start(self.start(&s, true, pos)?)),
                Event::End(_) => {
                    self.scopes.close();
                    return Ok(Item::End);
                }
                // A reference is its own event, so a text with references in it arrives in
                // pieces; every reader of an item appends the pieces.
                Event::Text(t) => return Ok(Item::Text(t.into_inner().into_owned())),
                Event::GeneralRef(r) => match reference_text(&r).map_err(|e| err(e.to_string()))? {
                    Some(text) => return Ok(Item::Text(text)),
                    None => return Err(err(format!("unknown entity reference &{};", &*r))),
                },
                Event::CData(c) => return Ok(Item::Text(c.into_inner().into_owned())),
                Event::Eof => return Err(err("unexpected end of input")),
                _ => {}
            }
        }
    }

    /// The next child element of the element whose start tag was read last at this level, the
    /// text before it passed over; `None` at the element's end.
    pub(super) fn next_child(&mut self) -> Result<Option<Start>, ReadError> {
        loop {
            match self.next_item()? {
                Item::Start(s) => return Ok(Some(s)),
                Item::Text(_) => {}
                Item::End => return Ok(None),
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

    /// Passes over the rest of the element `start` opened, whose start tag was read last.
    pub(super) fn skip(&mut self, start: &Start) -> Result<(), ReadError> {
        if start.empty {
            return Ok(());
        }
        let mut inside = 0usize;
        loop {
            match self.cursor.event()? {
                Event::Start(_) => {
                    inside += 1;
                    self.scopes.holds(inside)?;
                }
                Event::Empty(_) => self.scopes.holds(inside + 1)?,
                Event::End(_) if inside == 0 => break,
                Event::End(_) => inside -= 1,
                Event::Eof => return Err(err("unexpected end of input")),
                _ => {}
            }
        }
        self.scopes.close();
        Ok(())
    }

    /// Skips the rest of the element `start` opened and returns it as an opaque fragment.
    pub fn capture(&mut self, start: &Start) -> Result<Opaque, ReadError> {
        self.skip(start)?;
        let raw = String::from_utf8_lossy(&self.input[start.pos..self.cursor.position()]);
        let declared = alternate::declarations(&raw, &start.declares, |p| self.scopes.bound(p));
        self.repeat(declared.len())?;
        Ok(Opaque::declaring(&raw, &declared))
    }

    /// Reads the content of the element `start` opened, whose start tag was read last, with
    /// `look`, which goes to the element's end, and comes back to its start.
    pub(super) fn ahead<T>(
        &mut self,
        start: &Start,
        look: impl FnOnce(&mut Self) -> Result<T, ReadError>,
    ) -> Result<T, ReadError> {
        let own = self.scopes.own().to_vec();
        let mut cursor = Cursor::at(self.input, start.pos);
        cursor.event()?;
        let here = mem::replace(&mut self.cursor, cursor);
        let repeated = self.repeated;
        let found = look(self)?;
        self.cursor = here;
        // What was looked at is read again, and counts then.
        self.repeated = repeated;
        self.scopes.open(own)?;
        Ok(found)
    }

    /// Enters an element read as the complex type `ct`, until [`Reader::leave`].
    pub(super) fn enter(&mut self, ct: &'static str) -> Result<(), ReadError> {
        self.scopes.enter(ct)
    }

    pub(super) fn leave(&mut self) {
        self.scopes.leave();
    }
}

/// The prefixes the `mc:Choice` started by `choice` requires.
fn required(choice: &Start) -> Option<impl Iterator<Item = &str>> {
    choice
        .attrs
        .iter()
        .find(|a| a.local == "Requires" && a.uri.is_empty())
        .map(|a| a.value.split_whitespace())
}
