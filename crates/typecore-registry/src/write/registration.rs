//! Registering ids, relationships and parts in the writer.

use typecore_model::ids::ELEMENT_CREATION_ID_URI;

use super::*;

/// The types of a custom geometry's path, whose coordinates are in the path's own space
/// (`a:path@w` and `@h`), not in EMU.
const PATH_SPACE: &[&str] = &["a:CT_Path2D", "a:CT_AdjPoint2D", "a:CT_Path2DArcTo"];

impl<'r> Writer<'r> {
    /// A value the product writes as a part of its own in place of the relationship of the
    /// attribute `attr` of `ct` ([`crate::product::ProductWriting::write_part`]): its findings are reported at
    /// `source` in the order found, and the attribute takes the relationship to the part.
    pub(super) fn product_part(
        &mut self,
        ct: &str,
        attr: &str,
        value: &Prop,
        source: Option<&Source>,
    ) -> Option<String> {
        let written =
            (self.registry.product().writing.write_part)(self.parts.as_mut(), ct, attr, value);
        for (code, message) in written.findings {
            self.finding(code, source, message);
        }
        let (kind, target) = written.relationship?;
        Some(self.relate(kind, target))
    }

    /// Records the ID the innermost keyed node's shape took. A second node of the part
    /// stating the same key is `key-duplicate`, unless the two are the same element in the
    /// branches of one alternate content: a reference names the shape either branch writes.
    /// The nodes of one library expansion stand at the call's path and source, so the write
    /// paths tell them apart, and the diagnostic is placed at that call.
    pub(super) fn register_id(&mut self, id: &str) {
        let Some(Some(keyed)) = self.key_stack.last().cloned() else {
            return;
        };
        let key = shape_key(&keyed.key);
        match self.key_owners.get(&key) {
            None => {
                self.key_ids.insert(key.clone(), id.to_string());
                self.key_owners.insert(key, keyed);
            }
            Some(owner)
                if owner.path != keyed.path && !alternate_twins(&owner.path, &keyed.path) =>
            {
                let d = Diagnostic::new(
                    Code::KeyDuplicate,
                    format!("two elements of one part have the key {:?}", keyed.key),
                )
                .actual(keyed.key.as_str())
                .at(self.writing.clone());
                // The box layout reports two keyed elements it lays out before the part is
                // written; the same pair is reported once.
                let reported = self.findings.iter().any(|f| {
                    f.code == Code::KeyDuplicate && f.actual == d.actual && f.source == d.source
                });
                if !reported {
                    self.report(d);
                }
            }
            Some(_) => {}
        }
    }

    /// Replaces every shape reference of a written part with the ID of the shape it names.
    fn resolve_shape_references(&mut self, xml: String, source: Option<&Source>) -> String {
        let mut out = String::with_capacity(xml.len());
        let mut rest = xml.as_str();
        while let Some(at) = rest.find("@shape(") {
            out.push_str(&rest[..at]);
            let after = &rest[at + "@shape(".len()..];
            let Some(end) = after.find(')') else {
                out.push_str(&rest[at..]);
                rest = "";
                break;
            };
            let key = &after[..end];
            match self.key_ids.get(key) {
                Some(id) => out.push_str(id),
                None => {
                    let mut keys: Vec<&str> = self.key_ids.keys().map(String::as_str).collect();
                    keys.sort_unstable();
                    let named = |key: &str| key.replace(CLOSING, ")");
                    let expected: Vec<String> = keys.into_iter().map(named).collect();
                    self.report(
                        Diagnostic::new(
                            Code::ReferenceDangling,
                            format!("no shape of this part has the key {:?}", named(key)),
                        )
                        .actual(named(key))
                        .expected(expected)
                        .at(source),
                    );
                    out.push('0');
                }
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        out
    }

    /// The ID of the current part's relationship to `target`, adding it when new.
    pub fn relate(&mut self, kind: RelKind, target: RelTarget) -> String {
        if let Some(r) = self
            .rels
            .iter()
            .find(|r| r.kind == kind && r.target == target)
        {
            return r.id.clone();
        }
        // Structural relationships the package writer adds are `rId1`, `rId2`, …; these
        // take their own series so the two never meet.
        let id = format!("rIdA{}", self.rels.len() + 1);
        self.rels.push(Relationship {
            id: id.clone(),
            kind,
            target,
        });
        id
    }

    pub(super) fn note(&mut self, qname: &str) {
        if let Some((prefix, _)) = qname.split_once(':')
            && prefix != "xml"
            && !self.prefixes.contains(prefix)
        {
            self.prefixes.insert(prefix.to_string());
        }
    }

    /// `unit-missing` for a bare number other than 0 given to `prop`, a field of `owner`
    /// whose value type `ty` is written with a unit, in a module checked as authored. The
    /// value is still written, in the field's own integer unit, and `expected` says what it
    /// was read as. A custom geometry's path is in its own coordinate space, where a bare
    /// number is what is meant.
    pub fn check_unit(
        &mut self,
        owner: &str,
        ty: &str,
        prop: &str,
        value: &Prop,
        source: Option<&Source>,
    ) {
        let Prop::Number(n) = value else {
            return;
        };
        if PATH_SPACE.contains(&owner) {
            return;
        }
        if *n == 0.0 || self.profile(source) != Some(Profile::Authored) || !self.states(source, *n)
        {
            return;
        }
        let Some(reads_as) = crate::units::bare_reads_as(ty, *n) else {
            return;
        };
        let bare = crate::units::number(*n);
        self.report(
            Diagnostic::new(
                Code::UnitMissing,
                format!(
                    "{prop}: the bare number {bare} is read in the file's unit, as {reads_as}; \
                     write the value with its unit"
                ),
            )
            .prop(prop)
            .actual(bare)
            .expected([reads_as])
            .at(source),
        );
    }

    /// Whether the element written at `source` states the number `n` in its props.
    pub fn states(&self, source: Option<&Source>, n: f64) -> bool {
        self.authored_numbers.states(source, n)
    }

    /// The profile the element written at `source` is checked with, if any.
    pub fn profile(&self, source: Option<&Source>) -> Option<Profile> {
        self.profiles.as_ref()?.at(source)
    }

    pub fn finding(&mut self, code: Code, site: impl Into<Site>, message: String) {
        self.report(Diagnostic::new(code, message).at(site));
    }

    pub fn report(&mut self, mut diagnostic: Diagnostic) {
        // A child the tree's child rules refused before the build ([`Registry::expand_tree`])
        // is reported once, whoever else meets it.
        let same = |f: &Diagnostic| match diagnostic.code {
            Code::ChildNotAllowed => {
                f.code == diagnostic.code
                    && f.element.is_some()
                    && f.element == diagnostic.element
                    && f.source == diagnostic.source
            }
            Code::TextNotAllowed => f.code == diagnostic.code && f.source == diagnostic.source,
            _ => false,
        };
        if self.findings.iter().any(same) {
            return;
        }
        if diagnostic.source.is_some() && diagnostic.source == self.writing.source {
            if diagnostic.call_stack.is_empty() {
                diagnostic.call_stack = self.writing.call_stack.clone();
            }
            if diagnostic.element.is_none() {
                diagnostic.element = self.writing.element.clone();
            }
        }
        self.findings.push(diagnostic);
    }

    /// Runs `write` with `node` as the node being written.
    pub fn writing<T>(&mut self, node: &Node, write: impl FnOnce(&mut Self) -> T) -> T {
        let outer = std::mem::replace(&mut self.writing, Site::from(node));
        let out = write(self);
        self.writing = outer;
        out
    }

    /// Writes a part's root element with the namespace declarations it needs.
    pub fn part(&mut self, ct: &str, qname: &str, node: &Node, path: &str) -> Option<String> {
        self.rels.clear();
        self.piece(ct, qname, node, path)
    }

    /// Writes one element of a part written element by element, as [`part`](Self::part) writes
    /// a whole one: its relationships join those `rels` holds, the ones of the elements before
    /// it.
    pub fn piece(&mut self, ct: &str, qname: &str, node: &Node, path: &str) -> Option<String> {
        self.prefixes.clear();
        self.ids.clear();
        self.wrote_preserved.clear();
        self.wrote_alternates.clear();
        self.key_stack.clear();
        self.key_ids.clear();
        self.key_owners.clear();
        self.creation_seeds.clear();
        self.unit = self
            .registry
            .product()
            .units
            .filter(|units| units.root == ct)
            .map(|units| (units.prefix, path.to_string(), node.path.to_string()));
        // The numbers the part's shapes state are taken before any is given out.
        stated_shape_ids(node, &mut self.ids);
        let ty = self.registry.type_of(ct)?;
        let body = self.writing(node, |w| {
            w.element(
                &ty,
                qname,
                &node.props,
                &node.children,
                node.source.as_ref(),
                path,
            )
        });
        let mut decls = String::new();
        for prefix in std::mem::take(&mut self.prefixes) {
            match typecore_ooxml::uri_of(&prefix) {
                Some(uri) => decls.push_str(&format!(" xmlns:{prefix}=\"{uri}\"")),
                None => self.finding(
                    Code::PreservedInvalid,
                    node,
                    format!("no namespace for the prefix {prefix}"),
                ),
            }
        }
        let body = self.resolve_shape_references(body, node.source.as_ref());
        let insert_at = 1 + qname.len();
        Some(format!(
            "{}{}{}",
            &body[..insert_at],
            decls,
            &body[insert_at..]
        ))
    }

    /// The field or choice variant a child of component `name` fills in `ty`.
    pub fn target_for(&self, ty: &TypeBinding, name: &str) -> Vec<Target> {
        targets_for(self.registry, ty, name)
    }

    /// The field or choice variant a prop names.
    pub(super) fn prop_target(&self, ty: &TypeBinding, name: &str) -> Option<Target> {
        prop_names(ty)
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| *t)
    }
}

impl Writer<'_> {
    /// The `a16:creationId` extension of the shape-tree element being written, whose
    /// `p:cNvPr` is written at `path` (`docs/design/model.md`, 「식별자」): a GUID made from
    /// the slide's key and the element's key, or its path below the slide where it has no
    /// key, and its place among the elements of the slide written with the same key or path
    /// (the elements one library call expands to share their call's). Only an element
    /// written in an authored module of a slide takes one; an imported element keeps the one
    /// it was read with, and a branch of alternate content takes none, its element being the
    /// same in each branch.
    pub(super) fn creation_id(&mut self, path: &str) -> Option<String> {
        let (prefix, key, root) = self.unit.as_ref()?;
        if path.split('/').any(is_branch_step) {
            return None;
        }
        let element = self.writing.element.as_ref()?;
        if self.profile(self.writing.source.as_ref()) != Some(Profile::Authored) {
            return None;
        }
        let full = element.path.to_string();
        let below = full.strip_prefix(root.as_str())?;
        if below.is_empty() {
            // The shape tree's own properties: no element of it.
            return None;
        }
        // A key names the element wherever its source writes it: a call of a deck component
        // and the element its design draws with the call's key are one element.
        let base = match &element.key {
            Some(own) => format!("{prefix}:{key}/key:{own}"),
            None => format!("{prefix}:{key}{below}"),
        };
        let n = self.creation_seeds.entry(base.clone()).or_insert(0);
        let seed = format!("{base}#{n}");
        *n += 1;
        self.note("a16:creationId");
        Some(format!(
            "<a:ext uri=\"{ELEMENT_CREATION_ID_URI}\"><a16:creationId id=\"{}\"/></a:ext>",
            NodeId::of(&seed).guid()
        ))
    }
}

/// Whether a write path step is a branch of alternate content (`alt0`, `alt1`).
fn is_branch_step(step: &str) -> bool {
    step.strip_prefix("alt")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether two write paths are one element in two branches of an alternate content: they
/// differ, and only in their branch steps (`/alt0`, `/alt1`).
fn alternate_twins(a: &str, b: &str) -> bool {
    fn trunk(path: &str) -> String {
        path.split('/')
            .filter(|step| !is_branch_step(step))
            .collect::<Vec<_>>()
            .join("/")
    }
    a != b && trunk(a) == trunk(b)
}

/// Adds the shape numbers `node` and its descendants state (a `cNvPr` prop's `id`) to `ids`.
fn stated_shape_ids(node: &Node, ids: &mut BTreeSet<u32>) {
    fn in_props<'a>(props: impl Iterator<Item = (&'a String, &'a Prop)>, ids: &mut BTreeSet<u32>) {
        for (name, value) in props {
            in_value(name, value, ids);
        }
    }
    fn in_value(name: &str, value: &Prop, ids: &mut BTreeSet<u32>) {
        match value {
            Prop::Object(fields) => {
                if name == "cNvPr"
                    && let Some(id) = fields
                        .get("id")
                        .and_then(|v| lexical("i64", v).ok())
                        .and_then(|s| s.parse::<u32>().ok())
                {
                    ids.insert(id);
                }
                in_props(fields.iter(), ids);
            }
            Prop::List(items) => {
                for item in items {
                    in_value(name, item, ids);
                }
            }
            _ => {}
        }
    }
    in_props(node.props.iter(), ids);
    for child in &node.children {
        if let Child::Node(n) = child {
            stated_shape_ids(n, ids);
        }
    }
}
