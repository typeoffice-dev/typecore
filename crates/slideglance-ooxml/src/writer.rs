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

    /// Records a declaration the open element writes itself.
    pub(super) fn bind(&mut self, prefix: &str, uri: &str) {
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
        // A declaration kept with the markup compatibility attributes naming its prefix.
        if a.uri == XMLNS {
            self.attr(&a.qname, &a.value);
            return;
        }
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

    /// Writes a simple element whose value sits in its attribute `attr`, as PowerPoint writes
    /// `<cx:binCount val="5"/>`.
    pub fn simple_attr(&mut self, name: &str, attr: &str, value: &str) {
        self.open(name);
        self.attr(attr, value);
        self.close_empty();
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

pub(super) fn escape_attr(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
        .replace('\r', "&#13;")
}
