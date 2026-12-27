//! Writing one element.

use super::*;

impl<'r> Writer<'r> {
    /// Writes one element of type `ty`.
    pub fn element(
        &mut self,
        ty: &TypeBinding,
        qname: &str,
        props: &BTreeMap<String, Prop>,
        children: &[Child],
        source: Option<&Source>,
        path: &str,
    ) -> String {
        // A branch body is written without the required fields its branch lacks.
        let skip_required = std::mem::take(&mut self.branch);
        if !qname.is_empty() {
            self.note(qname);
        }
        // Convenience props resolve to schema props first.
        let writing = self.registry.product().writing;
        let expanded = match (writing.expand)(ty.ct, props) {
            Ok(p) => p,
            Err(errors) => {
                for e in errors {
                    let component = self.registry.component_name(ty.ct);
                    self.report(e.context(component).at(source));
                }
                (writing.without_conveniences)(ty.ct, props)
            }
        };
        let mut expanded = expanded;
        let registry = self.registry;
        let given_as_child = children.iter().any(|c| {
            matches!(c, Child::Node(n) if registry.is_component_of("a:CT_ShapeProperties", &n.component))
        });
        // Only what is authored states a rectangle for itself; a module marked imported writes
        // the geometry the package states, absent or not.
        if !given_as_child && self.profile(source) == Some(Profile::Authored) {
            (writing.authored_defaults)(ty.ct, &mut expanded);
        }
        // A shape or a picture whose line asks for a sketch is written with its sketched path
        // at the size it states; a shape whose height the build sets from its text takes it
        // after the fit, from the layout alone when the layout fits it.
        let fitted_later = self
            .writing
            .element
            .as_ref()
            .is_some_and(|e| self.sketched_after_fit.contains(&e.path));
        if writing.sketched_types.contains(&ty.ct)
            && (writing.sketch_requested)(props)
            && !fitted_later
        {
            let fits_text = matches!(props.get("autofit"), Some(Prop::String(a)) if a == "shape");
            if let Err(e) = (writing.write_sketch_path)(self.registry, &mut expanded, fits_text) {
                let component = self.registry.component_name(ty.ct);
                self.report(e.context(component).at(source));
            }
        }
        // The text body a prop gives (`txBody`, or the conveniences `body` and `listStyle`)
        // joins the one the element's paragraphs gather into, so the two write one element.
        let mut wrapper_props: BTreeMap<String, BTreeMap<String, Prop>> = BTreeMap::new();
        for child in children {
            let Child::Node(n) = child else { continue };
            let Some((wrapper, _)) = self.registry.child_wrap(ty.ct, &n.component) else {
                continue;
            };
            if wrapper_props.contains_key(&wrapper) {
                continue;
            }
            let field = match self.target_for(ty, &wrapper).first() {
                Some(Target::Field(i)) => prop_name(ty.fields[*i].field),
                _ => continue,
            };
            // A text body given with paragraphs of its own beside paragraph children gives
            // the paragraphs twice, which stays refused.
            if matches!(props.get(&field), Some(Prop::Object(o)) if o.contains_key("p")) {
                continue;
            }
            if let Some(Prop::Object(given)) = expanded.get(&field) {
                let given = given.clone();
                expanded.remove(&field);
                wrapper_props.insert(wrapper, given);
            }
        }
        let props = &expanded;
        // What fills each field: (prop or child) in order, by field index.
        let mut fills: BTreeMap<usize, Vec<Fill<'_>>> = BTreeMap::new();
        let mut text = String::new();
        let mut compatible = String::new();
        for (name, value) in props {
            if name == compatibility::MARKUP_COMPATIBILITY {
                match compatibility::write(value) {
                    Ok(written) => {
                        for (qname, v) in written {
                            if !qname.starts_with("xmlns:") {
                                self.note(&qname);
                            }
                            compatible.push_str(&format!(" {qname}=\"{}\"", escape(&v)));
                        }
                    }
                    Err(e) => self.report(
                        Diagnostic::new(Code::ValueInvalid, e)
                            .prop(name.as_str())
                            .at(source),
                    ),
                }
                continue;
            }
            match self.prop_target(ty, name) {
                Some(Target::Field(i)) if ty.fields[i].kind == FieldKind::Choice => {
                    match ordered_variants(ty, i, value) {
                        Ok(entries) => fills
                            .entry(i)
                            .or_default()
                            .extend(entries.into_iter().map(|(j, v)| Fill::Prop(Some(j), v))),
                        Err(e) => self.report(
                            Diagnostic::new(Code::ValueInvalid, format!("{name}: {e}"))
                                .prop(name.as_str())
                                .at(source),
                        ),
                    }
                }
                Some(Target::Field(i)) => fills.entry(i).or_default().push(Fill::Prop(None, value)),
                Some(Target::Variant(i, j)) => {
                    fills.entry(i).or_default().push(Fill::Prop(Some(j), value))
                }
                None => {
                    let names = prop_names(ty);
                    let conveniences = self
                        .registry
                        .product()
                        .writing
                        .conveniences
                        .iter()
                        .filter(|(c, ..)| *c == ty.ct)
                        .map(|(_, p, ..)| *p);
                    let expected = nearest(
                        name,
                        names.iter().map(|(n, _)| n.as_str()).chain(conveniences),
                        5,
                    );
                    self.report(
                        Diagnostic::new(
                            Code::PropUnknown,
                            format!(
                                "{} has no prop {name:?}",
                                self.registry.component_name(ty.ct)
                            ),
                        )
                        .prop(name.as_str())
                        .expected(expected)
                        .at(source),
                    );
                }
            }
        }
        let has_text_field = ty.fields.iter().any(|f| f.kind == FieldKind::Text);
        // Children a wrapping component gathers go into one node of it, where the first
        // of them stood.
        let mut gathered: Vec<Child> = Vec::new();
        let mut wraps: BTreeMap<String, usize> = BTreeMap::new();
        // Alternate content and XML kept as written: the field it goes in, how many of
        // that field's entries go before it, and its XML. Alternate content goes in the
        // first field its branches fill, after the entries written before it.
        let mut alternates: Vec<(Option<usize>, usize, String)> = Vec::new();
        for child in children {
            if let Child::Node(n) = child
                && n.component == ALTERNATE_CONTENT
            {
                gathered.push(child.clone());
                continue;
            }
            if let Child::Node(n) = child
                && n.component == PRESERVED
            {
                // XML kept as written goes before the field it was read before.
                let at = match n.props.get("before") {
                    Some(Prop::String(b)) => ty.fields.iter().position(|f| {
                        f.xml == b
                            || f.choice
                                .is_some_and(|c| c().variants.iter().any(|v| v.xml == b))
                    }),
                    _ => None,
                };
                let xml = match n.props.get("src") {
                    Some(Prop::String(src)) => self.preserved.get(src).cloned(),
                    _ => None,
                };
                match xml {
                    Some(xml) => {
                        // What the element's type declares is written as components, never
                        // kept as written.
                        let root = xml
                            .trim_start_matches('<')
                            .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                            .next()
                            .unwrap_or_default()
                            .to_string();
                        if read::writes_typed(
                            Some(self.registry.product().extensions),
                            ty,
                            &root,
                            &xml,
                        ) {
                            self.finding(
                                Code::ChildNotAllowed,
                                n,
                                format!(
                                    "Preserved holds {root}, which {} writes as a prop or a child",
                                    self.registry.component_name(ty.ct)
                                ),
                            );
                            continue;
                        }
                        let name = xml
                            .trim_start_matches('<')
                            .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                            .next()
                            .unwrap_or_default();
                        if let Some((prefix, local)) = name.split_once(':') {
                            // The fragment's own declaration binds its prefix (PowerPoint
                            // writes `ac:` for the drawing command namespace, which the
                            // namespace table gives to another); the table answers for a
                            // prefix the fragment leaves undeclared.
                            let uri = xml
                                .split(&format!("xmlns:{prefix}=\""))
                                .nth(1)
                                .and_then(|r| r.split('"').next())
                                .map(str::to_string)
                                .or_else(|| typecore_ooxml::uri_of(prefix).map(str::to_string));
                            if let Some(uri) = uri {
                                self.wrote_preserved.insert((uri, local.to_string()));
                            }
                        }
                        for (prefix, _) in xml
                            .split(['<', ' '])
                            .filter_map(|t| t.split_once(':'))
                            .filter(|(p, _)| {
                                !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric())
                            })
                        {
                            if typecore_ooxml::uri_of(prefix).is_some() {
                                self.prefixes.insert(prefix.to_string());
                            }
                        }
                        alternates.push((at, 0, xml));
                    }
                    None => self.finding(
                        Code::PreservedInvalid,
                        n,
                        "Preserved names a file preserved/manifest.json does not list as read"
                            .into(),
                    ),
                }
                continue;
            }
            if let Child::Node(n) = child
                && let Some((wrapper, own)) = self.registry.child_wrap(ty.ct, &n.component)
            {
                let at = *wraps.entry(wrapper.clone()).or_insert_with(|| {
                    let mut w = Node::new(wrapper.clone());
                    w.source = n.source.clone();
                    // The wrapper's own props, then the ones a prop for its field gives.
                    w.props = own;
                    w.props
                        .extend(wrapper_props.remove(&wrapper).unwrap_or_default());
                    // A text body the registry makes takes an empty list style, as
                    // PowerPoint writes every text body.
                    if self.registry.is_component_of(TEXT_BODY, &wrapper) {
                        w.props.entry("lstStyle".into()).or_insert(Prop::Bool(true));
                    }
                    gathered.push(Child::from(w));
                    gathered.len() - 1
                });
                if let Child::Node(w) = &mut gathered[at] {
                    w.children.push(child.clone());
                }
                continue;
            }
            gathered.push(child.clone());
        }
        // The fields left for children several single fields could take, by component.
        let mut in_order: BTreeMap<String, VecDeque<usize>> = BTreeMap::new();
        for child in &gathered {
            match child {
                // An element with no field holds no alternate content, as its rule says.
                Child::Node(n) if n.component == ALTERNATE_CONTENT && ty.fields.is_empty() => {
                    let parent = self.registry.component_name(ty.ct);
                    self.child_not_allowed(
                        &parent,
                        n,
                        source,
                        format!("{} cannot be a child of {parent}", n.component),
                    );
                }
                Child::Node(n) if n.component == ALTERNATE_CONTENT => {
                    let (at, xml) = self.alternate_content(ty, n, path);
                    let before = at.and_then(|i| fills.get(&i)).map_or(0, Vec::len);
                    alternates.push((at, before, xml));
                }
                Child::Text(t) if has_text_field => text.push_str(t),
                Child::Text(t) => match self.registry.text_slot(ty.ct) {
                    // Text joins into the one slot element.
                    Some(TextSlot::Field(xml)) => {
                        if let Some(i) = ty.fields.iter().position(|f| f.xml == xml) {
                            let entries = fills.entry(i).or_default();
                            match entries.last_mut() {
                                Some(Fill::Text(None, joined)) => joined.push_str(t),
                                _ => entries.push(Fill::Text(None, t.clone())),
                            }
                        }
                    }
                    // Text between other children keeps its place among them.
                    Some(TextSlot::Wrap(component)) => match self.target_for(ty, component).first()
                    {
                        Some(Target::Field(i)) => fills
                            .entry(*i)
                            .or_default()
                            .push(Fill::Text(None, t.clone())),
                        Some(Target::Variant(i, j)) => fills
                            .entry(*i)
                            .or_default()
                            .push(Fill::Text(Some(*j), t.clone())),
                        None => self.text_not_allowed(ty, source, None),
                    },
                    None if t.trim().is_empty() => {}
                    None => self.text_not_allowed(ty, source, Some(t)),
                },
                Child::Node(n) => match child_target(self.registry, ty, &n.component) {
                    Ok(Target::Field(i)) => fills.entry(i).or_default().push(Fill::Node(None, n)),
                    Ok(Target::Variant(i, j)) => {
                        fills.entry(i).or_default().push(Fill::Node(Some(j), n))
                    }
                    Err(0) => {
                        let parent = self.registry.component_name(ty.ct);
                        self.child_not_allowed(
                            &parent,
                            n,
                            source,
                            format!("{} cannot be a child of {parent}", n.component),
                        );
                    }
                    Err(_) => {
                        let count = gathered
                            .iter()
                            .filter(|c| matches!(c, Child::Node(m) if m.component == n.component))
                            .count();
                        let queue = in_order.entry(n.component.clone()).or_insert_with(|| {
                            in_schema_order(self.registry, ty, &n.component, count, |i| {
                                fills.contains_key(&i)
                            })
                        });
                        match queue.pop_front() {
                            Some(i) => fills.entry(i).or_default().push(Fill::Node(None, n)),
                            None => {
                                let fields: Vec<String> = self
                                    .target_for(ty, &n.component)
                                    .into_iter()
                                    .map(|t| match t {
                                        Target::Field(i) | Target::Variant(i, _) => {
                                            ty.fields[i].xml.to_string()
                                        }
                                    })
                                    .collect();
                                let site = child_site(n, source);
                                self.report(
                                    Diagnostic::new(
                                        Code::ChildAmbiguous,
                                        format!(
                                            "{} is ambiguous as a child of {}",
                                            n.component,
                                            self.registry.component_name(ty.ct)
                                        ),
                                    )
                                    .expected(fields)
                                    .at(site),
                                );
                            }
                        }
                    }
                },
            }
        }

        let mut attrs = String::new();
        let mut body = String::new();
        let mut nth = 0usize;
        for (i, f) in ty.fields.iter().enumerate() {
            let mut placed: Vec<(usize, &str)> = alternates
                .iter()
                .filter(|(at, _, _)| *at == Some(i))
                .map(|(_, before, xml)| (*before, xml.as_str()))
                .collect();
            placed.sort_by_key(|(before, _)| *before);
            let mut placed = placed.into_iter().peekable();
            while let Some((_, xml)) = placed.next_if(|(before, _)| *before == 0) {
                body.push_str(xml);
            }
            let entries = fills.remove(&i).unwrap_or_default();
            match f.kind {
                FieldKind::Attribute => {
                    let value = entries.iter().find_map(|e| match e {
                        Fill::Prop(None, v) => Some(*v),
                        _ => None,
                    });
                    if let Some(v) = value {
                        self.check_unit(ty.ct, f.value, f.xml, v, source);
                    }
                    let value = match value {
                        Some(v @ (Prop::Object(_) | Prop::List(_)))
                            if self
                                .registry
                                .product()
                                .writing
                                .part_attributes
                                .contains(&(ty.ct, f.xml)) =>
                        {
                            self.product_part(ty.ct, f.xml, v, source)
                        }
                        Some(v) => match lexical(f.value, v) {
                            Ok(s) if f.xml.starts_with("r:") => self.reference(ty, f, &s, source),
                            Ok(s)
                                if self.registry.is_shape_reference(ty.ct, f.xml)
                                    && !is_shape_number(&s) =>
                            {
                                Some(shape_token(&escape(&s)))
                            }
                            Ok(s) if ty.ct == "a:CT_NonVisualDrawingProps" && f.xml == "id" => {
                                self.check_facets(ty, f, &s, source);
                                self.register_id(&s);
                                Some(s)
                            }
                            Ok(s) => {
                                self.check_facets(ty, f, &s, source);
                                Some(s)
                            }
                            Err(e) => {
                                self.report(
                                    Diagnostic::new(Code::ValueInvalid, format!("{}: {e}", f.xml))
                                        .prop(f.xml)
                                        .at(source),
                                );
                                None
                            }
                        },
                        None => self.automatic(ty, f, path),
                    };
                    if let Some(v) = value {
                        self.note(f.xml);
                        attrs.push(' ');
                        attrs.push_str(f.xml);
                        attrs.push_str("=\"");
                        escape_into(&mut attrs, &v);
                        attrs.push('"');
                    }
                }
                FieldKind::Text => {}
                FieldKind::Child | FieldKind::Choice => {
                    if !f.many && entries.len() > 1 {
                        self.finding(
                            Code::ChildCount,
                            source,
                            format!(
                                "{} takes one {}, given {}",
                                self.registry.component_name(ty.ct),
                                field_label(f),
                                entries.len()
                            ),
                        );
                    }
                    if entries.is_empty()
                        && f.required
                        && f.kind == FieldKind::Child
                        && !skip_required
                    {
                        // A required element with nothing given is written empty, with
                        // the elements it requires in turn.
                        if let Some(element) = f.element {
                            let child = element();
                            body.push_str(&self.element(
                                &child,
                                f.xml,
                                &BTreeMap::new(),
                                &[],
                                source,
                                &format!("{path}/{}", f.xml),
                            ));
                        }
                    }
                    for (k, entry) in entries.into_iter().enumerate() {
                        while let Some((_, xml)) = placed.next_if(|(before, _)| *before <= k) {
                            body.push_str(xml);
                        }
                        nth += 1;
                        body.push_str(&self.fill(ty, f, entry, source, &format!("{path}/{nth}")));
                    }
                }
            }
            for (_, xml) in placed {
                body.push_str(xml);
            }
        }
        for (_, _, xml) in alternates.iter().filter(|(at, _, _)| at.is_none()) {
            body.push_str(xml);
        }
        attrs.push_str(&compatible);
        if ty.ct == "a:CT_NonVisualDrawingProps"
            && !body.contains("a16:creationId")
            && let Some(ext) = self.creation_id(path)
        {
            // The element's own extension list is its last child.
            body = match body.strip_suffix("</a:extLst>") {
                Some(head) => format!("{head}{ext}</a:extLst>"),
                None => format!("{body}<a:extLst>{ext}</a:extLst>"),
            };
        }
        escape_into(&mut body, &text);
        if qname.is_empty() {
            return body;
        }
        let xml = written(qname, &attrs, &body);
        if ty.ct == "a:CT_PresetGeometry2D" {
            self.check_adjusts(&xml, source);
        }
        xml
    }
}

/// The element `qname` with the attributes `attrs`, each with the space before it, and `content`.
fn written(qname: &str, attrs: &str, content: &str) -> String {
    let marks = "<></>".len();
    let mut xml = String::with_capacity(2 * qname.len() + attrs.len() + content.len() + marks);
    xml.push('<');
    xml.push_str(qname);
    xml.push_str(attrs);
    if content.is_empty() {
        xml.push_str("/>");
    } else {
        xml.push('>');
        xml.push_str(content);
        xml.push_str("</");
        xml.push_str(qname);
        xml.push('>');
    }
    xml
}

/// Where a child was written, or its parent where it records no position.
fn child_site(n: &Node, parent: Option<&Source>) -> Site {
    let mut site = Site::from(n);
    if site.source.is_none() {
        site.source = parent.cloned();
    }
    site
}

impl Writer<'_> {
    /// `child-not-allowed` for `n` under `parent`, with a fix per authoring component
    /// that `parent` takes and that takes `n` in turn: wrapping `n` in it.
    pub fn child_not_allowed(
        &mut self,
        parent: &str,
        n: &Node,
        parent_source: Option<&Source>,
        message: String,
    ) {
        let wrappers = self.wrappers(parent, &n.component);
        let site = child_site(n, parent_source);
        let mut d = Diagnostic::new(Code::ChildNotAllowed, message).expected(wrappers.clone());
        if let Some(source) = &n.source {
            for w in &wrappers {
                if let Some(edits) = wrap_edits(source, w) {
                    d = d.fix(Fix::new(
                        FixKind::WRAP_IN,
                        &[("wrapper", w)],
                        edits,
                        Applicability::MaybeIncorrect,
                    ));
                }
            }
        }
        self.report(d.at(site));
    }

    /// The authoring components `parent` takes as children that take `child` in turn.
    fn wrappers(&self, parent: &str, child: &str) -> Vec<String> {
        let Some(accepted) = self.queries.accepted(parent) else {
            return Vec::new();
        };
        accepted
            .components
            .iter()
            .filter(|c| {
                self.queries.is_authoring(c)
                    && self
                        .queries
                        .accepted(c)
                        .is_some_and(|a| a.components.contains(child))
            })
            .cloned()
            .collect()
    }

    /// `text-not-allowed` for text in a `ty` element, naming the components it takes
    /// that hold text.
    fn text_not_allowed(&mut self, ty: &TypeBinding, source: Option<&Source>, text: Option<&str>) {
        let parent = self.registry.component_name(ty.ct);
        let holders: Vec<String> = self
            .queries
            .accepted(&parent)
            .map(|a| {
                a.components
                    .into_iter()
                    .filter(|c| self.queries.accepted(c).is_some_and(|a| a.text))
                    .collect()
            })
            .unwrap_or_default();
        let message = match text {
            Some(t) => format!("{parent} cannot hold text {t:?}"),
            None => format!("{parent} cannot hold text"),
        };
        let mut d = Diagnostic::new(Code::TextNotAllowed, message).expected(holders);
        if let Some(t) = text {
            d = d.actual(t);
        }
        self.report(d.at(source));
    }
}
