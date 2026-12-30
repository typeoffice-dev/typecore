//! Alternate content, references, fills and preset adjusts.

use typecore_model::geometry::{StatedPreset, stated_presets};
use typecore_model::relationship::ProductTarget;

use super::*;

/// The most values of an enumeration a refused value is told all of.
const TOKENS_TOLD_WHOLE: usize = 12;

impl<'r> Writer<'r> {
    /// Refuses a preset geometry whose `a:avLst` PowerPoint asks to repair: one stating some of
    /// the adjust values the preset takes, another name, or all of them in another order than
    /// the standard's ([`StatedPreset::refused`]).
    /// Assembling the deck refuses the same lists again on every path into a package; this
    /// one names the source position.
    pub(super) fn check_adjusts(&mut self, xml: &str, source: Option<&Source>) {
        // The element is written without namespace declarations; `a` is DrawingML's.
        let declared = format!(
            r#"<r xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{xml}</r>"#
        );
        for refused in stated_presets(&declared)
            .into_iter()
            .filter_map(StatedPreset::refused)
        {
            let takes = if refused.takes.is_empty() {
                "none".to_owned()
            } else {
                refused.takes.join(", ")
            };
            self.finding(
                Code::AdjustPartial,
                source,
                format!(
                    "a:prstGeom {}: a:avLst states [{}]; PowerPoint asks to repair a preset \
                     whose a:avLst does not state every adjust value it takes ({takes}) in that \
                     order, or none",
                    refused.preset,
                    refused.stated.join(", ")
                ),
            );
        }
    }

    /// Refuses an attribute value outside the range, length or pattern its simple type allows
    /// ([`typecore_model::facets`]) or outside its enumeration, naming the source position.
    pub(super) fn check_value(
        &mut self,
        ty: &TypeBinding,
        f: &FieldBinding,
        value: &str,
        source: Option<&Source>,
    ) {
        if let Err(e) = self.registry.product().facets.check(ty.ct, f.xml, value) {
            self.report(value_range(&e).at(source));
        }
        self.check_token(ty.ct, f.value, f.xml, value, source);
    }

    /// Refuses `value` in an authored module where `value_ty`, the value type the binding of
    /// `name` in `ct` names, is an enumeration that does not list it.
    fn check_token(
        &mut self,
        ct: &str,
        value_ty: &str,
        name: &str,
        value: &str,
        source: Option<&Source>,
    ) {
        let registry = self.registry;
        let Some(listed) = registry.enumeration(namespace(ct), value_ty) else {
            return;
        };
        // A module marked imported keeps a value other producers write, so a deck that carries
        // one still opens and draws; only what is authored is refused.
        if listed.tokens.contains(&value) || self.profile(source) != Some(Profile::Authored) {
            return;
        }
        // Every value of a short list helps, of a long one those like the value written.
        let tokens = listed.tokens.iter().copied();
        let expected = match listed.tokens.len() <= TOKENS_TOLD_WHOLE {
            true => tokens.map(str::to_owned).collect(),
            false => nearest(value, tokens, 5),
        };
        let message = format!("{value:?} is not a value of {name}");
        self.report(
            Diagnostic::new(Code::EnumInvalid, message)
                .prop(name)
                .actual(value)
                .expected(expected)
                .at(source),
        );
    }

    /// An `AlternateContent` node of an element of type `ty`: its `Choice` and `Fallback`
    /// children each hold props and children of `ty`'s fields. Returns the field the
    /// branches first fill, where the alternate content goes, and its XML.
    pub(super) fn alternate_content(
        &mut self,
        ty: &TypeBinding,
        node: &Node,
        path: &str,
    ) -> (Option<usize>, String) {
        let mut out = String::from("<mc:AlternateContent>");
        self.note("mc:AlternateContent");
        self.wrote_alternates.insert(ty.ct);
        let mut first: Option<usize> = None;
        for (n, branch) in node.children.iter().enumerate() {
            let Child::Node(b) = branch else { continue };
            let (tag, requires) = match b.component.as_str() {
                CHOICE => ("mc:Choice", b.props.get("requires")),
                FALLBACK => ("mc:Fallback", None),
                other => {
                    self.finding(
                        Code::ChildNotAllowed,
                        b,
                        format!("AlternateContent holds Choice and Fallback, not {other}"),
                    );
                    continue;
                }
            };
            let mut props = b.props.clone();
            props.remove("requires");
            let namespaces = props.remove("namespaces");
            for name in props.keys() {
                if let Some(Target::Field(i) | Target::Variant(i, _)) = self.prop_target(ty, name) {
                    first = Some(first.map_or(i, |f| f.min(i)));
                }
            }
            for c in &b.children {
                if let Child::Node(cn) = c
                    && let Ok(Target::Field(i) | Target::Variant(i, _)) =
                        child_target(self.registry, ty, &cn.component)
                {
                    first = Some(first.map_or(i, |f| f.min(i)));
                }
            }
            out.push('<');
            out.push_str(tag);
            if let Some(Prop::String(r)) = requires {
                let (declarations, rest) = alternate::choice_declarations(r, namespaces.as_ref());
                self.prefixes.extend(rest);
                out.push_str(&declarations);
                out.push_str(&format!(" Requires=\"{}\"", escape(r)));
            }
            out.push('>');
            self.branch = true;
            let body = self.element(
                ty,
                "",
                &props,
                &b.children,
                b.source.as_ref(),
                &format!("{path}/alt{n}"),
            );
            out.push_str(&body);
            out.push_str(&format!("</{tag}>"));
        }
        out.push_str("</mc:AlternateContent>");
        (first, out)
    }

    /// A referring attribute: what the deck wrote becomes a relationship of the part, and
    /// the attribute takes its ID.
    pub(super) fn reference(
        &mut self,
        ty: &TypeBinding,
        f: &FieldBinding,
        value: &str,
        source: Option<&Source>,
    ) -> Option<String> {
        // An empty reference names no relationship: a media picture's click action.
        if value.is_empty() {
            return Some(String::new());
        }
        let Some(kind) = self.registry.rel_kind(ty.ct, f.xml) else {
            self.finding(
                Code::PropUnknown,
                source,
                format!("{}@{} is set by the builder, not written", ty.ct, f.xml),
            );
            return None;
        };
        // A kind the product states before the target comes first.
        let stated = self.registry.product().stated_rel_kind(kind, value);
        let (kind, value) = match value.strip_prefix(rels::INK_XML_PREFIX) {
            _ if let Some(stated) = stated => stated,
            Some(path) if kind == RelKind::Ink => (RelKind::InkXml, path),
            // An embedded file that is a package takes the package relationship, as
            // PowerPoint embeds a workbook.
            _ if kind == RelKind::OleObject && rels::is_package(value) => (RelKind::Package, value),
            // An HD Photo file takes the hdphoto relationship, as PowerPoint relates the
            // picture layer of an artistic effect.
            _ if kind == RelKind::Image && rels::is_hd_photo(value) => (RelKind::HdPhoto, value),
            // A media file the package relates by another media kind than the attribute's.
            _ => match rels::stated_media_kind(value) {
                Some((stated, path)) if rels::media_prefix(kind).is_some() => (stated, path),
                _ => (kind, value),
            },
        };
        let units = self.registry.product().units;
        match rels::target(
            value,
            source.map(|s| s.file.as_str()),
            units.map(|u| u.prefix),
        ) {
            // A link to another build unit (a slide) is the unit's relationship, not a
            // hyperlink one.
            Ok(target @ RelTarget::Product(ProductTarget::Unit(_))) => {
                units.map(|units| self.relate(units.kind, target))
            }
            // A chart's data in a linked workbook: PowerPoint relates a workbook outside
            // the package as an OLE object, the package relationship being for an embedded
            // one.
            Ok(target @ RelTarget::External(_)) if kind == RelKind::Package => {
                Some(self.relate(RelKind::OleObject, target))
            }
            // A link to a file of the deck names that file where it lies, outside the package:
            // an external relationship to its path from the deck folder, the file not put into
            // the package. PowerPoint 16.114 keeps such a relative target as written when it
            // saves, wherever it saves, and copies no file; a link to a part of the package
            // holding the file makes it ask to repair the package (measured,
            // `testing/powerpoint-probes/deck-file-links`). The path is written with the
            // escapes PowerPoint 16.114 writes ([`rels::file_link_target`]).
            Ok(RelTarget::Asset(path)) if kind == RelKind::Hyperlink => {
                Some(self.relate(kind, RelTarget::External(rels::file_link_target(&path))))
            }
            Ok(target) => Some(self.relate(kind, target)),
            Err(e) => {
                self.report(
                    Diagnostic::new(Code::AssetMissing, format!("{}: {e}", f.xml))
                        .prop(f.xml)
                        .actual(value)
                        .at(source),
                );
                None
            }
        }
    }

    /// A value the registry gives when the source gives none: a shape's ID, from the
    /// shape's provenance so it stays put when other shapes come and go, its name, and a
    /// text field's ID, from the field's provenance.
    pub(super) fn automatic(
        &mut self,
        ty: &TypeBinding,
        f: &FieldBinding,
        path: &str,
    ) -> Option<String> {
        if ty.ct == "a:CT_TextField" && f.xml == "id" {
            return Some(guid(&format!("field:{path}")));
        }
        if ty.ct != "a:CT_NonVisualDrawingProps" {
            return None;
        }
        match f.xml {
            "id" => {
                // A number another shape of the part already has moves on to the next free one.
                let mut id = NodeId::of(path).shape_number();
                while !self.ids.insert(id) {
                    id = if id >= 0x7fff_ffff { 2 } else { id + 1 };
                }
                let id = id.to_string();
                self.register_id(&id);
                Some(id)
            }
            "name" => Some(String::new()),
            _ => None,
        }
    }

    pub(super) fn fill(
        &mut self,
        owner: &TypeBinding,
        f: &FieldBinding,
        entry: Fill<'_>,
        source: Option<&Source>,
        path: &str,
    ) -> String {
        let (variant, xml, element, value_ty, value_attr) = match (entry.variant(), f.choice) {
            (Some(j), Some(choice)) => {
                let v = choice().variants[j];
                (
                    Some(j),
                    v.xml,
                    v.element(Some(self.registry.product().extensions)),
                    v.value,
                    v.value_attr,
                )
            }
            _ => (None, f.xml, f.element, f.value, f.value_attr),
        };
        let _ = variant;
        match entry {
            Fill::Node(_, n) => match element {
                Some(element) => {
                    let ty = element();
                    let path = match &n.key {
                        Some(k) => format!("{path}[{k}]"),
                        None => path.to_string(),
                    };
                    if let Some(k) = n.key.as_deref().filter(|k| key_is_shape_number(k)) {
                        self.report(
                            Diagnostic::new(
                                Code::ValueInvalid,
                                format!(
                                    "the key {k:?} reads as a shape number, so a reference to \
                                     it would name the shape with that number, not this one"
                                ),
                            )
                            .prop("key")
                            .actual(k)
                            .expected([format!("{}-{k}", kebab(&n.component))])
                            .at(n),
                        );
                    }
                    self.key_stack.push(n.key.clone().map(|key| Keyed {
                        key,
                        path: path.clone(),
                    }));
                    let out = self.writing(n, |w| {
                        w.element(
                            &ty,
                            xml,
                            &n.props,
                            &n.children,
                            n.source.as_ref().or(source),
                            &path,
                        )
                    });
                    self.key_stack.pop();
                    out
                }
                None => String::new(),
            },
            Fill::Text(_, t) => match element {
                // A paragraph's text becomes a run holding it.
                Some(element) => {
                    let ty = element();
                    self.element(&ty, xml, &BTreeMap::new(), &[Child::Text(t)], source, path)
                }
                None => self.simple_element(owner, xml, value_ty, value_attr, &t, source),
            },
            Fill::Prop(_, value) => self.prop_element(
                owner, xml, element, value_ty, value_attr, value, source, path,
            ),
        }
    }

    /// A simple element of `owner` holding `lexical`, in its value attribute when it has one;
    /// a value outside the element's simple type, whose value type is `value_ty`, is refused at
    /// `source`.
    fn simple_element(
        &mut self,
        owner: &TypeBinding,
        xml: &str,
        value_ty: &str,
        value_attr: Option<&str>,
        lexical: &str,
        source: Option<&Source>,
    ) -> String {
        if let Err(e) = self
            .registry
            .product()
            .facets
            .check_child(owner.ct, xml, lexical)
        {
            self.report(value_range(&e).at(source));
        }
        self.check_token(owner.ct, value_ty, xml, lexical, source);
        self.note(xml);
        match value_attr {
            Some(attr) => format!("<{xml} {attr}=\"{}\"/>", escape(lexical)),
            None => format!("<{xml}>{}</{xml}>", escape(lexical)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn prop_element(
        &mut self,
        owner: &TypeBinding,
        xml: &str,
        element: Option<fn() -> TypeBinding>,
        value_ty: &str,
        value_attr: Option<&str>,
        value: &Prop,
        source: Option<&Source>,
        path: &str,
    ) -> String {
        match (value, element) {
            (Prop::List(items), _) => items
                .iter()
                .enumerate()
                .map(|(k, item)| {
                    let path = format!("{path}.{k}");
                    self.prop_element(
                        owner, xml, element, value_ty, value_attr, item, source, &path,
                    )
                })
                .collect(),
            (Prop::Null | Prop::Bool(false), Some(_)) => String::new(),
            (Prop::Bool(true), Some(element)) => {
                self.element(&element(), xml, &BTreeMap::new(), &[], source, path)
            }
            (Prop::Object(props), Some(element)) => {
                self.element(&element(), xml, props, &[], source, path)
            }
            (_, Some(_)) => {
                self.finding(Code::ValueInvalid, source, format!("{xml} takes an object"));
                String::new()
            }
            (v, None) => match lexical(value_ty, v) {
                Ok(s) => {
                    self.check_unit(owner.ct, value_ty, xml, v, source);
                    self.simple_element(owner, xml, value_ty, value_attr, &s, source)
                }
                Err(e) => {
                    self.finding(Code::ValueInvalid, source, format!("{xml}: {e}"));
                    String::new()
                }
            },
        }
    }
}

/// One thing that fills a field: a prop value, a child node or text, with the choice
/// variant it fills.
pub(super) enum Fill<'a> {
    Prop(Option<usize>, &'a Prop),
    Node(Option<usize>, &'a Node),
    Text(Option<usize>, String),
}

impl Fill<'_> {
    fn variant(&self) -> Option<usize> {
        match self {
            Fill::Prop(v, _) | Fill::Node(v, _) | Fill::Text(v, _) => *v,
        }
    }
}
