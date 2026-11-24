//! The pull reader over an element and its children.

use std::borrow::Cow;

use quick_xml::escape::EscapeError;
use quick_xml::events::BytesRef;
use quick_xml::events::attributes::Attribute;

use super::*;

pub(super) fn err(m: impl Into<String>) -> ReadError {
    ReadError(m.into())
}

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
        let mut inner = quick_xml::Reader::from_reader(input);
        inner.config_mut().trim_text(false);
        Reader {
            input,
            inner,
            scopes: Vec::new(),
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

    /// A reader over a branch of this reader's input, understanding the same namespaces
    /// and carrying the same codecs.
    pub fn branch<'b>(&self, input: &'b [u8]) -> Reader<'b> {
        let mut r = Reader::new(input);
        r.understood = self.understood.clone();
        r.extensions = self.extensions;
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
            let key = a.key.as_ref().to_string();
            let value = attribute_value(&a)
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
        let name = s.name().as_ref().to_string();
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
        // A prefix a markup compatibility attribute names is declared where it stands, even
        // when nothing in the element uses it: the declaration is kept with the attributes
        // when the namespace table does not bind the prefix to the same namespace, so the
        // element is written with it.
        let named: BTreeSet<String> = attrs
            .iter()
            .filter(|a| a.uri == MC && MC_PREFIX_LISTS.contains(&a.local.as_str()))
            .flat_map(|a| {
                a.value
                    .split_whitespace()
                    .map(|t| t.split(':').next().unwrap_or(t).to_string())
                    .collect::<Vec<_>>()
            })
            .collect();
        for p in named {
            if let Some(u) = self.lookup(&p)
                && uri_of(&p) != Some(u.as_str())
            {
                attrs.push(Attr {
                    uri: XMLNS.to_string(),
                    local: p.clone(),
                    qname: format!("xmlns:{p}"),
                    value: u,
                });
            }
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
