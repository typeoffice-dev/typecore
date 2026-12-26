//! The XML tree the reader parses and serializes.

use super::*;

/// One element of a parsed fragment, no deeper than [`MAX_DEPTH`].
#[derive(Debug, Default, Clone)]
pub(super) struct Element {
    pub(super) name: String,
    pub(super) attrs: Vec<(String, String)>,
    pub(super) content: Vec<Content>,
}

#[derive(Debug, Clone)]
pub(super) enum Content {
    Element(Element),
    Text(String),
}

impl Element {
    pub(super) fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|c| match c {
                Content::Text(t) => Some(t.as_str()),
                Content::Element(_) => None,
            })
            .collect()
    }

    /// The lexical value of this element read as simple content: its text when it carries no
    /// attribute, or its `value_attr` attribute when that is the only one and there is no
    /// text. `None` when reading it would drop an attribute or its text.
    pub(super) fn simple_value(&self, value_attr: Option<&str>) -> Option<String> {
        let attrs: Vec<&(String, String)> = self
            .attrs
            .iter()
            .filter(|(k, _)| k != "xmlns" && !k.starts_with("xmlns:"))
            .collect();
        match (attrs.as_slice(), value_attr) {
            ([], _) => Some(self.text()),
            ([(k, v)], Some(name)) if k == name && self.text().trim().is_empty() => Some(v.clone()),
            _ => None,
        }
    }
}

pub(super) fn parse(xml: &str) -> Result<Element, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    let attrs = |e: &BytesStart<'_>| -> Result<Vec<(String, String)>, String> {
        e.attributes()
            .map(|a| {
                let a = a.map_err(|e| e.to_string())?;
                let key = a.key.as_ref().to_owned();
                let value = attribute_value(&a).map_err(|e| e.to_string())?.into_owned();
                Ok((key, value))
            })
            .collect()
    };
    // A reference is its own event, so a text with references in it arrives in pieces; the
    // pieces of one text are joined into one text node. `joining` is set while the last
    // content pushed is such a piece.
    let mut joining = false;
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        let piece = match &event {
            Event::Text(t) => Some(t.to_string()),
            Event::GeneralRef(r) => Some(
                reference_text(r)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("unknown entity reference &{};", &**r))?,
            ),
            _ => None,
        };
        if let Some(piece) = piece {
            if let Some(parent) = stack.last_mut() {
                match parent.content.last_mut() {
                    Some(Content::Text(text)) if joining => text.push_str(&piece),
                    _ => parent.content.push(Content::Text(piece)),
                }
            }
            joining = true;
            continue;
        }
        joining = false;
        match event {
            Event::Start(e) => {
                if stack.len() == MAX_DEPTH {
                    return Err(format!(
                        "elements more than {MAX_DEPTH} deep inside one another"
                    ));
                }
                stack.push(Element {
                    name: e.name().as_ref().to_owned(),
                    attrs: attrs(&e)?,
                    content: Vec::new(),
                });
            }
            Event::Empty(e) => {
                let element = Element {
                    name: e.name().as_ref().to_owned(),
                    attrs: attrs(&e)?,
                    content: Vec::new(),
                };
                match stack.last_mut() {
                    Some(parent) => parent.content.push(Content::Element(element)),
                    None => root = Some(element),
                }
            }
            Event::CData(t) => {
                let text = t.into_inner().into_owned();
                if let Some(parent) = stack.last_mut() {
                    parent.content.push(Content::Text(text));
                }
            }
            Event::End(_) => {
                let Some(done) = stack.pop() else {
                    return Err("an end tag closes nothing".into());
                };
                match stack.last_mut() {
                    Some(parent) => parent.content.push(Content::Element(done)),
                    None => root = Some(done),
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    root.ok_or_else(|| "the fragment has no element".into())
}

fn escape(s: &str, quote: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if quote => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// An element as XML, with the attributes (namespace declarations among them) it was
/// read with.
pub(super) fn serialize(e: &Element) -> String {
    let mut out = String::new();
    write_into(&mut out, e);
    out
}

fn write_into(out: &mut String, e: &Element) {
    out.push('<');
    out.push_str(&e.name);
    for (k, v) in &e.attrs {
        out.push_str(&format!(" {k}=\"{}\"", escape(v, true)));
    }
    if e.content.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for c in &e.content {
        match c {
            Content::Element(x) => write_into(out, x),
            Content::Text(t) => out.push_str(&escape(t, false)),
        }
    }
    out.push_str(&format!("</{}>", e.name));
}

/// The prop value of an attribute or a simple element's text, by the Rust type that holds
/// it: a number or a boolean when the type takes one and the value reads back the same.
pub(super) fn value(ty: &str, text: &str) -> Prop {
    match ty {
        "bool" | "units::OnOff" => match text {
            "1" | "true" | "on" => Prop::Bool(true),
            "0" | "false" | "off" => Prop::Bool(false),
            _ => Prop::String(text.to_string()),
        },
        "i64"
        | "u64"
        | "units::XsdDouble"
        | "units::Emu"
        | "units::Measure"
        | "units::AdjCoordinate"
        | "units::Percent"
        | "units::WholePercent"
        | "units::Angle"
        | "units::FontSize"
        | "units::TextPoint"
        | "units::Twips"
        | "units::AnimateValueTime" => match text.parse::<f64>() {
            Ok(x) if number(x) == text => Prop::Number(x),
            _ => Prop::String(text.to_string()),
        },
        _ => Prop::String(text.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_with_references_is_one_text_node() {
        let e = parse("<a:t>x &amp; y<b/>&lt;&#65;<![CDATA[&]]></a:t>").unwrap();
        let texts: Vec<&str> = e
            .content
            .iter()
            .filter_map(|c| match c {
                Content::Text(t) => Some(t.as_str()),
                Content::Element(_) => None,
            })
            .collect();
        assert_eq!(texts, ["x & y", "<A", "&"]);
        assert_eq!(serialize(&e), "<a:t>x &amp; y<b/>&lt;A&amp;</a:t>");
    }
}
