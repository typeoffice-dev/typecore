//! Writing an opaque fragment without the namespace declarations the output already
//! provides where it lands.
//!
//! A captured fragment declares every prefix it uses (see [`crate::Opaque`]), so it
//! stays self-contained wherever it is read again. Written into a document, those
//! declarations are redundant where the document already binds the prefix the same
//! way, and some consumers refuse the redundancy (PowerPoint's chartex reader asks to
//! repair a part whose `<cx:binCount>` re-declares `cx`).

use quick_xml::escape::unescape;
use quick_xml::events::Event;

use crate::{ReadError, err, uri_of};

/// A fragment as written, and the declarations in it the root may make instead: each
/// as its span in `xml` and its prefix.
pub(crate) struct Elided {
    pub xml: String,
    pub deferred: Vec<(usize, usize, String)>,
}

/// One attribute of a start tag: its span (from the whitespace before it to the
/// closing quote), its name and its raw value.
struct Span<'a> {
    start: usize,
    end: usize,
    key: &'a str,
    value: &'a str,
}

/// Writes `xml` without each namespace declaration whose prefix is already bound to
/// the same URI at its place, given the declarations `outer` the enclosing elements
/// write (innermost frame last). A declaration binding a prefix no enclosing element
/// declares to its [`crate::NAMESPACES`] URI is redundant only when the root ends up
/// declaring that prefix, which is known once the document is written, so it is kept
/// and returned in `deferred`. Every declaration that is not dropped binds its prefix
/// for the tag's descendants (a deferred one too: when it goes, the root binds the
/// prefix the same way).
pub(crate) fn elide(xml: &str, outer: &[Vec<(String, String)>]) -> Result<Elided, ReadError> {
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut frames: Vec<Vec<(String, String)>> = Vec::new();
    let mut out = String::with_capacity(xml.len());
    let mut deferred: Vec<(usize, usize, String)> = Vec::new();
    let mut copied = 0usize;
    loop {
        let pos = reader.buffer_position() as usize;
        let open = match reader.read_event().map_err(|e| err(e.to_string()))? {
            Event::Start(_) => true,
            Event::Empty(_) => false,
            Event::End(_) => {
                frames.pop();
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        let end = reader.buffer_position() as usize;
        let mut frame = Vec::new();
        for a in attributes(&xml[pos..end])? {
            let prefix = match a.key.strip_prefix("xmlns") {
                Some("") => "",
                Some(rest) => match rest.strip_prefix(':') {
                    Some(p) if p != "xml" => p,
                    _ => continue,
                },
                None => continue,
            };
            let uri = unescape(a.value).map_err(|e| err(e.to_string()))?;
            let bound = frames
                .iter()
                .rev()
                .chain(outer.iter().rev())
                .flat_map(|f| f.iter().rev())
                .find(|(p, _)| p == prefix)
                .map(|(_, u)| u.as_str());
            if bound == Some(uri.as_ref()) {
                out.push_str(&xml[copied..pos + a.start]);
                copied = pos + a.end;
                continue;
            }
            if bound.is_none() && !prefix.is_empty() && uri_of(prefix) == Some(uri.as_ref()) {
                out.push_str(&xml[copied..pos + a.start]);
                let start = out.len();
                out.push_str(&xml[pos + a.start..pos + a.end]);
                copied = pos + a.end;
                deferred.push((start, out.len(), prefix.to_string()));
            }
            frame.push((prefix.to_string(), uri.into_owned()));
        }
        if open {
            frames.push(frame);
        }
    }
    out.push_str(&xml[copied..]);
    Ok(Elided { xml: out, deferred })
}

/// The attributes of a start tag (`<name ...>` or `<name .../>`) with their spans.
fn attributes(tag: &str) -> Result<Vec<Span<'_>>, ReadError> {
    let b = tag.as_bytes();
    let space = |c: u8| matches!(c, b' ' | b'\t' | b'\r' | b'\n');
    let mut i = 1;
    while i < b.len() && !space(b[i]) && b[i] != b'/' && b[i] != b'>' {
        i += 1;
    }
    let mut out = Vec::new();
    loop {
        let start = i;
        while i < b.len() && space(b[i]) {
            i += 1;
        }
        if i >= b.len() || b[i] == b'/' || b[i] == b'>' {
            return Ok(out);
        }
        let key_start = i;
        while i < b.len() && !space(b[i]) && b[i] != b'=' {
            i += 1;
        }
        let key = &tag[key_start..i];
        while i < b.len() && space(b[i]) {
            i += 1;
        }
        if b.get(i) != Some(&b'=') {
            return Err(err(format!("attribute {key} without a value in {tag}")));
        }
        i += 1;
        while i < b.len() && space(b[i]) {
            i += 1;
        }
        let quote = match b.get(i) {
            Some(&q @ (b'"' | b'\'')) => q,
            _ => return Err(err(format!("unquoted attribute {key} in {tag}"))),
        };
        let value_start = i + 1;
        let value_end = tag[value_start..]
            .bytes()
            .position(|c| c == quote)
            .map(|n| value_start + n)
            .ok_or_else(|| err(format!("unterminated attribute {key} in {tag}")))?;
        i = value_end + 1;
        out.push(Span {
            start,
            end: i,
            key,
            value: &tag[value_start..value_end],
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attr, Item, MC, Opaque, Reader, Writer, uri_of};

    const CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
    const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

    fn opaque(xml: &str) -> Opaque {
        Opaque {
            xml: xml.to_string(),
        }
    }

    /// The namespace URI and local name of every element of `xml`, in document order,
    /// as the namespace-aware reader resolves them.
    fn names(xml: &str) -> Vec<(String, String)> {
        let mut r = Reader::new(xml.as_bytes());
        let root = r.root().unwrap();
        let mut out = vec![(root.uri.clone(), root.local.clone())];
        let mut depth = usize::from(!root.empty);
        while depth > 0 {
            match r.next_item().unwrap() {
                Item::Start(s) => {
                    out.push((s.uri.clone(), s.local.clone()));
                    if !s.empty {
                        depth += 1;
                    }
                }
                Item::End => depth -= 1,
                Item::Text(_) => {}
            }
        }
        out
    }

    fn uris(xml: &str) -> Vec<String> {
        names(xml).into_iter().map(|n| n.0).collect()
    }

    /// The root's start tag.
    fn root_tag(xml: &str) -> &str {
        &xml[..xml.find('>').unwrap()]
    }

    /// `root` holding a typed `<a:t>` when `sibling` is set and then `fragment`, each
    /// written through a child writer after `attrs` on the root, the way a derived type
    /// writes its children.
    fn written(root: &str, attrs: &[Attr], sibling: bool, fragment: &str) -> String {
        let mut w = Writer::default();
        w.open(root);
        for a in attrs {
            w.unknown_attr(a);
        }
        let mut c = w.child();
        if sibling {
            c.simple("a:t", "x");
        }
        c.opaque(&opaque(fragment));
        w.close_start();
        w.join(c);
        w.end(root);
        w.finish()
    }

    fn attr(prefix: &str, uri: &str) -> Attr {
        Attr {
            uri: uri.to_string(),
            local: "v".to_string(),
            qname: format!("{prefix}:v"),
            value: "1".to_string(),
        }
    }

    #[test]
    fn a_declaration_the_root_makes_is_not_written_on_the_fragment() {
        let out = written(
            "cx:chartSpace",
            &[],
            false,
            &format!(r#"<cx:binCount xmlns:cx="{CX}" val="5"/>"#),
        );
        assert!(out.contains(r#"<cx:binCount val="5"/>"#), "{out}");
        assert_eq!(out.matches("xmlns:cx=").count(), 1, "{out}");
        assert_eq!(names(&out)[1], (CX.to_string(), "binCount".to_string()));
    }

    #[test]
    fn a_declaration_is_removed_where_it_was_written_after_the_writers_join() {
        // The typed sibling written first in the same child writer puts the fragment
        // past the start of that writer's output, so its span moves on joining.
        let out = written(
            "p:sld",
            &[],
            true,
            &format!(r#"<a:r xmlns:a="{A}" b="1"/>"#),
        );
        assert!(out.contains(r#"<a:t>x</a:t><a:r b="1"/></p:sld>"#), "{out}");
        assert!(
            root_tag(&out).contains(&format!(r#"xmlns:a="{A}""#)),
            "{out}"
        );
        assert_eq!(uris(&out), [uri_of("p").unwrap(), A, A]);
    }

    #[test]
    fn a_declaration_the_root_does_not_make_stays_on_the_fragment() {
        let out = written(
            "p:sld",
            &[],
            false,
            &format!(r#"<a:t xmlns:a="{A}">x</a:t>"#),
        );
        assert!(
            out.contains(&format!(r#"<a:t xmlns:a="{A}">x</a:t>"#)),
            "{out}"
        );
        assert!(!root_tag(&out).contains("xmlns:a="), "{out}");
        assert_eq!(names(&out)[1], (A.to_string(), "t".to_string()));
    }

    #[test]
    fn a_declaration_an_enclosing_element_makes_is_not_written_on_the_fragment() {
        let out = written(
            "a:root",
            &[attr("q", "urn:q")],
            false,
            r#"<q:e xmlns:q="urn:q"/>"#,
        );
        assert!(out.contains("<q:e/>"), "{out}");
        assert_eq!(names(&out)[1], ("urn:q".to_string(), "e".to_string()));
    }

    #[test]
    fn a_declaration_of_a_closed_element_does_not_reach_a_later_fragment() {
        let mut w = Writer::default();
        w.open("a:root");
        w.close_start();
        w.open("a:x");
        w.unknown_attr(&attr("q", "urn:q"));
        w.close_empty();
        w.open("a:y");
        w.unknown_attr(&attr("q", "urn:q"));
        w.close_start();
        w.end("a:y");
        w.opaque(&opaque(r#"<q:e xmlns:q="urn:q"/>"#));
        w.end("a:root");
        let out = w.finish();
        assert!(out.contains(r#"<q:e xmlns:q="urn:q"/>"#), "{out}");
        assert_eq!(names(&out)[3], ("urn:q".to_string(), "e".to_string()));
    }

    #[test]
    fn a_declaration_is_recognized_in_any_lexical_form() {
        let out = written(
            "cx:chartSpace",
            &[],
            false,
            &format!("<cx:binCount\n  xmlns:cx = '{CX}'\tval=\"5\"/>"),
        );
        assert!(out.contains("<cx:binCount\tval=\"5\"/>"), "{out}");
        let out = written(
            "a:root",
            &[attr("q", "urn:a&b")],
            false,
            r#"<q:e xmlns:q="urn:a&amp;b"/>"#,
        );
        assert!(out.contains("<q:e/>"), "{out}");
        assert_eq!(names(&out)[1], ("urn:a&b".to_string(), "e".to_string()));
    }

    #[test]
    fn a_declaration_the_output_lacks_is_written() {
        let out = written("a:root", &[], false, r#"<z:e xmlns:z="urn:z"/>"#);
        assert!(out.contains(r#"<z:e xmlns:z="urn:z"/>"#), "{out}");
        assert_eq!(names(&out)[1], ("urn:z".to_string(), "e".to_string()));
    }

    #[test]
    fn a_declaration_binding_a_prefix_differently_is_written() {
        // An enclosing element binds `a` to another URI, so the table URI is declared
        // again even though the root declares it too.
        let mut w = Writer::default();
        w.open("p:sld");
        let mut c = w.child();
        c.simple("a:t", "x");
        c.open("p:x");
        c.unknown_attr(&attr("a", "urn:other"));
        c.close_start();
        c.opaque(&opaque(&format!(r#"<a:e xmlns:a="{A}"/>"#)));
        c.end("p:x");
        w.close_start();
        w.join(c);
        w.end("p:sld");
        let out = w.finish();
        assert!(out.contains(&format!(r#"<a:e xmlns:a="{A}"/>"#)), "{out}");
        assert_eq!(names(&out)[3], (A.to_string(), "e".to_string()));
        // The fragment binds a prefix to another URI than the root does.
        let out = written("a:root", &[], false, r#"<a:e xmlns:a="urn:other"/>"#);
        assert!(out.contains(r#"<a:e xmlns:a="urn:other"/>"#), "{out}");
        assert_eq!(names(&out)[1], ("urn:other".to_string(), "e".to_string()));
    }

    #[test]
    fn a_declaration_inside_a_fragment_is_judged_against_the_fragments_own_bindings() {
        let out = written(
            "a:root",
            &[],
            false,
            r#"<b:x xmlns:b="urn:b"><b:y xmlns:b="urn:b"/><b:z xmlns:b="urn:c"><b:w xmlns:b="urn:c"/></b:z><b:v xmlns:b="urn:b"/></b:x>"#,
        );
        assert!(
            out.contains(
                r#"<b:x xmlns:b="urn:b"><b:y/><b:z xmlns:b="urn:c"><b:w/></b:z><b:v/></b:x>"#
            ),
            "{out}"
        );
        assert_eq!(
            uris(&out)[1..],
            ["urn:b", "urn:b", "urn:c", "urn:c", "urn:b"]
        );
    }

    #[test]
    fn a_declaration_under_one_the_root_may_make_is_judged_by_its_ancestor() {
        // The outer declaration waits for the root; the inner one repeats it and goes
        // whichever way the outer one does.
        let fragment = format!(r#"<a:p xmlns:a="{A}"><a:r xmlns:a="{A}"/></a:p>"#);
        let out = written("p:sld", &[], false, &fragment);
        assert!(
            out.contains(&format!(r#"<a:p xmlns:a="{A}"><a:r/></a:p>"#)),
            "{out}"
        );
        let out = written("p:sld", &[], true, &fragment);
        assert!(out.contains(r#"<a:p><a:r/></a:p>"#), "{out}");
        assert_eq!(uris(&out)[2..], [A, A]);
    }

    #[test]
    fn a_default_namespace_is_written_unless_an_enclosing_element_declares_it() {
        let mut w = Writer::default();
        w.open("Relationships");
        w.attr("xmlns", "urn:rel");
        w.close_start();
        w.opaque(&opaque(r#"<Relationship xmlns="urn:rel" Id="1"/>"#));
        w.opaque(&opaque(r#"<Other xmlns="urn:x"/>"#));
        w.end("Relationships");
        let out = w.finish();
        assert!(out.contains(r#"<Relationship Id="1"/>"#), "{out}");
        assert!(out.contains(r#"<Other xmlns="urn:x"/>"#), "{out}");
        assert_eq!(uris(&out), ["urn:rel", "urn:rel", "urn:x"]);
        // With no enclosing default namespace, the fragment's own is kept.
        let out = written("a:root", &[], false, r#"<Rel xmlns="urn:rel"/>"#);
        assert!(out.contains(r#"<Rel xmlns="urn:rel"/>"#), "{out}");
    }

    #[test]
    fn a_fragment_written_as_the_document_keeps_its_declarations() {
        let mut w = Writer::default();
        let xml = format!(r#"<cx:binCount xmlns:cx="{CX}" val="5"/>"#);
        w.opaque(&opaque(&xml));
        assert_eq!(w.finish(), xml);
    }

    #[test]
    fn an_ignorable_prefix_stays_declared_when_its_declaration_goes() {
        let a14 = uri_of("a14").unwrap();
        let ignorable = Attr {
            uri: MC.to_string(),
            local: "Ignorable".to_string(),
            qname: "mc:Ignorable".to_string(),
            value: "a14".to_string(),
        };
        let out = written(
            "p:sld",
            &[ignorable],
            false,
            &format!(
                r#"<a:ext xmlns:a="{A}" xmlns:mc="{MC}" xmlns:a14="{a14}" mc:Ignorable="a14"><a14:x/></a:ext>"#
            ),
        );
        assert!(
            out.contains(&format!(
                r#"<a:ext xmlns:a="{A}" mc:Ignorable="a14"><a14:x/></a:ext>"#
            )),
            "{out}"
        );
        for (p, u) in [("mc", MC), ("a14", a14)] {
            assert!(
                root_tag(&out).contains(&format!(r#"xmlns:{p}="{u}""#)),
                "{p} in {out}"
            );
        }
        assert_eq!(names(&out)[2], (a14.to_string(), "x".to_string()));
    }
}
