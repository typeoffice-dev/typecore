//! The writer that serializes an element tree.

use super::*;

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

    /// Writes a declaration of `prefix` on the open element.
    pub(super) fn declare(&mut self, prefix: &str, uri: &str) {
        self.out.push_str(" xmlns:");
        self.out.push_str(prefix);
        push_value(&mut self.out, uri);
        self.bind(prefix, uri);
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
        push_attr(&mut self.out, name, value);
    }

    pub fn unknown_attr(&mut self, a: &Attr) {
        // A declaration kept with the markup compatibility attributes naming its prefix.
        if *a.uri == *XMLNS {
            self.attr(&a.qname, &a.value);
            return;
        }
        if let Some((p, _)) = a.qname.split_once(':') {
            if p != "xml" && uri_of(p) != Some(&*a.uri) {
                let bound = self
                    .scopes
                    .last()
                    .is_some_and(|own| own.iter().any(|(q, uri)| q == p && **uri == *a.uri));
                if !bound {
                    self.declare(p, &a.uri);
                }
            } else if p != "xml" {
                self.note(&a.qname);
            }
        }
        if *a.uri == *MC && a.local == "Ignorable" {
            self.ignorable
                .extend(a.value.split_whitespace().map(str::to_string));
        }
        push_attr(&mut self.out, &a.qname, &a.value);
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
        push_escaped(&mut self.out, t, &['&', '<', '>']);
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

    /// Writes a simple element whose value sits in its attribute `attr`, as PowerPoint writes
    /// `<cx:binCount val="5"/>`.
    pub fn simple_attr(&mut self, name: &str, attr: &str, value: &str) {
        self.open(name);
        self.attr(attr, value);
        self.close_empty();
    }

    /// The written XML with the namespaces it uses declared on its root, and without
    /// the declarations in opaque fragments that repeat one of the root's.
    pub fn finish(self) -> String {
        let mut needed = self.used.clone();
        needed.extend(self.ignorable.iter().cloned());
        needed.retain(|p| uri_of(p).is_some());
        let Some(at) = self.root_at else {
            return self.out;
        };
        let mut out = String::with_capacity(self.out.len());
        out.push_str(&self.out[..at]);
        for p in &needed {
            if let Some(u) = uri_of(p) {
                out.push_str(&format!(" xmlns:{p}=\"{u}\""));
            }
        }
        // Every span lies after the root's name, in the order written.
        let mut copied = at;
        for (s, t, p) in &self.deferred {
            if needed.contains(p) {
                out.push_str(&self.out[copied..*s]);
                copied = *t;
            }
        }
        out.push_str(&self.out[copied..]);
        out
    }
}

/// Adds the attribute `name` to the tag `out` ends in.
pub(super) fn push_attr(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    push_value(out, value);
}

/// Adds the value of the attribute whose name `out` ends in.
fn push_value(out: &mut String, value: &str) {
    out.push_str("=\"");
    push_escaped(out, value, &['&', '<', '"', '\n', '\t', '\r']);
    out.push('"');
}

/// Adds `text` with a reference in place of each character of `special`.
fn push_escaped(out: &mut String, text: &str, special: &[char]) {
    let mut rest = text;
    while let Some(at) = rest.find(special) {
        out.push_str(&rest[..at]);
        let mut after = rest[at..].chars();
        match after.next() {
            Some('&') => out.push_str("&amp;"),
            Some('<') => out.push_str("&lt;"),
            Some('>') => out.push_str("&gt;"),
            Some('"') => out.push_str("&quot;"),
            Some(c) => out.push_str(&format!("&#{};", u32::from(c))),
            None => {}
        }
        rest = after.as_str();
    }
    out.push_str(rest);
}
