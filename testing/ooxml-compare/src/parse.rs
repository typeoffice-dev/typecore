//! Parsing XML into the comparison tree.

use quick_xml::escape::{resolve_predefined_entity, unescape};

use super::*;

/// Parses XML into a normalized tree. `rels` resolves `r:` attribute values.
pub fn parse(xml: &[u8], rels: Option<&Relationships>) -> Result<Element, Error> {
    parse_with(xml, rels, None, true)
}

/// Parses a part of a package into a normalized tree: `rels` resolves its `r:` attribute
/// values and `referrer` the `dsp:dataModelExt/@relId` of a diagram's data part, which
/// names a relationship of the part that relates the data part (the slide), not one of
/// its own.
pub fn parse_part(
    xml: &[u8],
    rels: Option<&Relationships>,
    referrer: Option<&Relationships>,
) -> Result<Element, Error> {
    parse_with(xml, rels, referrer, true)
}

/// Parses XML with attribute values as written, for a comparison whose expected side
/// already holds the canonical form of every value.
pub fn parse_exact(xml: &[u8]) -> Result<Element, Error> {
    parse_with(xml, None, None, false)
}

fn parse_with(
    xml: &[u8],
    rels: Option<&Relationships>,
    referrer: Option<&Relationships>,
    normalize: bool,
) -> Result<Element, Error> {
    let mut reader = NsReader::from_reader(xml);
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut buf = Vec::new();
    loop {
        let (resolved, event) = reader
            .read_resolved_event_into(&mut buf)
            .map_err(|e| Error::Xml(e.to_string()))?;
        match event {
            Event::Start(ref s) | Event::Empty(ref s) => {
                let name = Name {
                    ns: ns_of(&resolved)?,
                    local: s.local_name().as_ref().to_owned(),
                };
                let mut attributes = BTreeMap::new();
                for a in s.attributes() {
                    let a = a.map_err(|e| Error::Xml(e.to_string()))?;
                    let key = a.key;
                    if key.as_ref() == "xmlns" || key.as_ref().starts_with("xmlns:") {
                        continue;
                    }
                    let (res, local) = reader.resolver().resolve_attribute(key);
                    let ns = ns_of(&res)?;
                    // Unescaped with the white space as written, not normalised.
                    let raw = unescape(&a.value)
                        .map_err(|e| Error::Xml(e.to_string()))?
                        .into_owned();
                    let names_rel = if ns == RELATIONSHIPS_NS {
                        rels
                    } else if ns.is_empty()
                        && local.as_ref() == "relId"
                        && name.ns == DIAGRAM_2008_NS
                        && name.local == "dataModelExt"
                    {
                        referrer
                    } else {
                        None
                    };
                    let value = if ns == RELATIONSHIPS_NS || names_rel.is_some() {
                        match names_rel.and_then(|r| r.get(&raw)) {
                            Some((ty, target)) => format!("rel({ty} -> {target})"),
                            None => raw,
                        }
                    } else if normalize {
                        normalize_value(&raw)
                    } else {
                        raw
                    };
                    attributes.insert(
                        Name {
                            ns,
                            local: local.as_ref().to_owned(),
                        },
                        value,
                    );
                }
                let element = Element {
                    name,
                    attributes,
                    children: Vec::new(),
                };
                if matches!(event, Event::Start(_)) {
                    stack.push(element);
                } else {
                    attach(&mut stack, &mut root, element);
                }
            }
            Event::End(_) => {
                let mut element = stack
                    .pop()
                    .ok_or_else(|| Error::Xml("unbalanced end tag".into()))?;
                finish(&mut element);
                attach(&mut stack, &mut root, element);
            }
            Event::Text(t) => push_text(&mut stack, t.into_inner().into_owned()),
            // A reference is its own event; push_text joins it to the text around it.
            Event::GeneralRef(r) => {
                let text = match r
                    .resolve_char_ref()
                    .map_err(|e| Error::Xml(e.to_string()))?
                {
                    Some(ch) => ch.to_string(),
                    None => resolve_predefined_entity(&r)
                        .ok_or_else(|| Error::Xml(format!("unknown entity reference &{};", &*r)))?
                        .to_owned(),
                };
                push_text(&mut stack, text);
            }
            Event::CData(c) => push_text(&mut stack, c.into_inner().into_owned()),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    root.ok_or_else(|| Error::Xml("no root element".into()))
}

fn ns_of(r: &ResolveResult<'_>) -> Result<String, Error> {
    match r {
        ResolveResult::Bound(ns) => Ok(ns.as_ref().to_owned()),
        ResolveResult::Unbound => Ok(String::new()),
        ResolveResult::Unknown(p) => Err(Error::Xml(format!("undeclared prefix {}", p))),
    }
}

fn push_text(stack: &mut [Element], text: String) {
    if let Some(top) = stack.last_mut() {
        if let Some(Node::Text(prev)) = top.children.last_mut() {
            prev.push_str(&text);
        } else {
            top.children.push(Node::Text(text));
        }
    }
}

/// Drops whitespace-only text from an element that has element children.
pub(super) fn finish(element: &mut Element) {
    if element
        .children
        .iter()
        .any(|c| matches!(c, Node::Element(_)))
    {
        element
            .children
            .retain(|c| !matches!(c, Node::Text(t) if t.trim().is_empty()));
    }
    if let [Node::Text(t)] = element.children.as_slice()
        && t.is_empty()
    {
        element.children.clear();
    }
}

fn attach(stack: &mut [Element], root: &mut Option<Element>, element: Element) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(Node::Element(element)),
        None => *root = Some(element),
    }
}
