//! The registry's reading entry points.

use super::*;
use crate::queries::ProductQueries;

impl Registry {
    /// The node an element of type `ct`, written by the model, is written from, and the
    /// paths of what no prop or child could hold. `rels` maps each relationship ID the
    /// element uses to what a deck writes for it: a target, or a tag list's names and
    /// values. A media file's target carries the relationship kind it is related by in front
    /// (`video:media/clip.mp4`); the node keeps it where the attribute relates by another
    /// kind.
    pub fn node_from_xml(
        &self,
        ct: &str,
        xml: &str,
        rels: &BTreeMap<String, Prop>,
    ) -> Result<(Node, Vec<String>), String> {
        let ty = self
            .type_of(ct)
            .ok_or_else(|| format!("the model has no type {ct}"))?;
        let root = parse(xml)?;
        let mut reader = NodeReader::new(self, rels);
        let node = reader.node(&ty, &root, &root.name);
        reader.problems.extend(
            reader
                .preserved
                .iter()
                .map(|f| format!("{}: kept as written", f.path)),
        );
        Ok((node, reader.problems))
    }

    /// As [`Registry::node_from_xml`], with the elements no type declares kept as
    /// `Preserved` nodes whose files, numbered from `first`, are returned by deck path.
    pub fn node_from_xml_preserving(
        &self,
        ct: &str,
        xml: &str,
        rels: &BTreeMap<String, Prop>,
        first: usize,
    ) -> Result<PreservingRead, String> {
        let ty = self
            .type_of(ct)
            .ok_or_else(|| format!("the model has no type {ct}"))?;
        let root = parse(xml)?;
        let mut reader = NodeReader::new(self, rels);
        reader.next_preserved = first;
        let node = reader.node(&ty, &root, &root.name);
        Ok(PreservingRead {
            node,
            problems: reader.problems,
            preserved: reader.preserved,
        })
    }
}

impl Registry {
    /// The XML a node writes as an element `qname` of type `ct`, the relationships it
    /// refers through, or what the model could not take from it, the refusals answered by
    /// `queries`.
    pub fn xml_from_node_with(
        &self,
        queries: &dyn ProductQueries,
        ct: &str,
        qname: &str,
        node: &Node,
    ) -> Result<(String, Vec<Relationship>), Vec<Diagnostic>> {
        let mut writer = Writer::new(self, queries);
        let xml = writer.part(ct, qname, node, "node");
        match xml {
            Some(xml) if writer.findings.is_empty() => Ok((xml, std::mem::take(&mut writer.rels))),
            Some(_) => Err(writer.findings),
            None => Err(vec![Diagnostic::new(
                Code::PartInvalid,
                format!("the model has no type {ct}"),
            )]),
        }
    }
}

impl Registry {
    /// What a deck writes for the schema row `xml` of type `ct`: the prop or variant prop
    /// that writes it, `structure` for what the package writer sets from the deck's
    /// structure, or `None` when no component can write it.
    pub fn component_of(&self, ct: &str, xml: &str) -> Option<String> {
        let ty = self.type_of(ct)?;
        if xml.starts_with("r:") {
            if self.product().package_writer_sets.contains(&(ct, xml)) {
                return Some("structure".into());
            }
            self.rel_kind(ct, xml)?;
        }
        let (i, variant) = ty
            .fields
            .iter()
            .enumerate()
            .find_map(|(i, f)| match f.kind {
                FieldKind::Attribute | FieldKind::Child if f.xml == xml => Some((i, None)),
                FieldKind::Choice => f.choice.and_then(|c| {
                    c().variants
                        .iter()
                        .position(|v| v.xml == xml)
                        .map(|j| (i, Some(j)))
                }),
                _ => None,
            })?;
        prop_names(&ty)
            .iter()
            .find_map(|(name, target)| match (*target, variant) {
                (Target::Field(f), None) if f == i => Some(name.clone()),
                (Target::Variant(f, j), Some(v)) if f == i && j == v => Some(name.clone()),
                _ => None,
            })
    }
}
