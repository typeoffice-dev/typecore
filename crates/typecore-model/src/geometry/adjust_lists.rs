//! The preset adjust lists PowerPoint asks to repair, found in written XML.

use quick_xml::NsReader;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use typecore_ooxml::attribute_value;

use super::{opens_with, preset_adjusts};

/// The DrawingML main namespace, which `a:prstGeom`, `a:avLst` and `a:gd` are in.
const DRAWINGML: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// A preset geometry whose `a:avLst` PowerPoint asks to repair
/// ([`super::Definition::opens_with_adjusts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedAdjusts {
    /// The preset's name (`a:prstGeom@prst`).
    pub preset: String,
    /// The adjust names the list states, in the order written.
    pub stated: Vec<String>,
    /// The adjust names the preset takes, in the standard's order.
    pub takes: Vec<String>,
}

/// A preset geometry as XML states it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatedPreset {
    /// The preset's name (`a:prstGeom@prst`), empty where none is stated.
    pub preset: String,
    /// The adjust names its `a:avLst` states, in the order written.
    pub stated: Vec<String>,
}

impl StatedPreset {
    /// Whether the standard defines the preset: PowerPoint asks to repair a deck holding a name
    /// it does not define.
    pub fn is_known(&self) -> bool {
        preset_adjusts(&self.preset).is_some()
    }

    /// The preset where its `a:avLst` states adjust values PowerPoint asks to repair: some of
    /// the ones the preset takes, another name, or all of them in another order. A preset the
    /// standard does not define is left to [`is_known`](Self::is_known).
    pub fn refused(self) -> Option<RefusedAdjusts> {
        let takes = preset_adjusts(&self.preset)?;
        let names: Vec<&str> = self.stated.iter().map(String::as_str).collect();
        if opens_with(takes, &names) {
            return None;
        }
        Some(RefusedAdjusts {
            preset: self.preset,
            takes: takes.iter().map(|(name, _)| (*name).to_owned()).collect(),
            stated: self.stated,
        })
    }
}

/// Every `a:prstGeom` in `xml` with the adjust names it states, in document order. Reading
/// stops at the first malformed byte; what was read before it is still answered.
pub fn stated_presets(xml: &str) -> Vec<StatedPreset> {
    let mut reader = NsReader::from_str(xml);
    let mut out = Vec::new();
    // The open `a:prstGeom` and the names its `a:avLst` stated so far.
    let mut open: Option<StatedPreset> = None;
    loop {
        let (ns, event) = match reader.read_resolved_event() {
            Ok((ResolveResult::Bound(ns), event)) => (ns.as_ref() == DRAWINGML, event),
            Ok((_, Event::Eof)) | Err(_) => break,
            Ok((_, event)) => (false, event),
        };
        match event {
            Event::Start(e) | Event::Empty(e) if ns => {
                let attr = |key: &str| {
                    e.attributes()
                        .with_checks(false)
                        .flatten()
                        .find(|a| a.key.as_ref() == key)
                        .and_then(|a| attribute_value(&a).ok().map(|v| v.into_owned()))
                };
                match e.local_name().as_ref() {
                    "prstGeom" => {
                        out.extend(open.take());
                        open = Some(StatedPreset {
                            preset: attr("prst").unwrap_or_default(),
                            stated: Vec::new(),
                        });
                    }
                    "gd" => {
                        if let Some(preset) = open.as_mut() {
                            preset.stated.push(attr("name").unwrap_or_default());
                        }
                    }
                    _ => {}
                }
            }
            Event::End(e) if ns && e.local_name().as_ref() == "prstGeom" => {
                out.extend(open.take());
            }
            _ => {}
        }
    }
    out.extend(open.take());
    out
}

/// Every `a:prstGeom` in `xml`, in document order, whose `a:avLst` states adjust values
/// PowerPoint asks to repair ([`StatedPreset::refused`]).
pub fn refused_adjust_lists(xml: &str) -> Vec<RefusedAdjusts> {
    let presets = stated_presets(xml).into_iter();
    presets.filter_map(StatedPreset::refused).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    #[test]
    fn a_partial_list_is_refused_and_a_whole_or_empty_one_is_not() {
        let xml = format!(
            r#"<r {A}><a:prstGeom prst="upArrow"><a:avLst><a:gd name="adj1" fmla="val 1"/></a:avLst></a:prstGeom><a:prstGeom prst="upArrow"><a:avLst/></a:prstGeom><a:prstGeom prst="upArrow"><a:avLst><a:gd name="adj1" fmla="val 1"/><a:gd name="adj2" fmla="val 2"/></a:avLst></a:prstGeom><a:prstGeom prst="rect"/></r>"#
        );
        assert_eq!(
            refused_adjust_lists(&xml),
            vec![RefusedAdjusts {
                preset: "upArrow".into(),
                stated: vec!["adj1".into()],
                takes: vec!["adj1".into(), "adj2".into()],
            }]
        );
    }

    #[test]
    fn the_namespace_decides_not_the_prefix() {
        let xml = r#"<r xmlns:d="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:a="urn:other"><d:prstGeom prst="upArrow"><d:avLst><d:gd name="adj2" fmla="val 1"/><d:gd name="adj1" fmla="val 1"/></d:avLst></d:prstGeom><a:prstGeom prst="upArrow"><a:avLst><a:gd name="adj1" fmla="val 1"/></a:avLst></a:prstGeom></r>"#;
        let refused = refused_adjust_lists(xml);
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].stated, ["adj2", "adj1"]);
    }

    #[test]
    fn a_preset_the_standard_lacks_is_unknown() {
        let xml = format!(
            r#"<r {A}><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:prstGeom prst="zzUnknown"/><a:prstGeom prst="Rect"><a:avLst/></a:prstGeom><a:prstGeom><a:avLst/></a:prstGeom></r>"#
        );
        let presets = stated_presets(&xml);
        let unknown = presets.iter().filter(|p| !p.is_known());
        let names: Vec<&str> = unknown.map(|p| p.preset.as_str()).collect();
        assert_eq!(names, ["zzUnknown", "Rect", ""]);
        // What an unknown preset states is left to the name's own check.
        assert_eq!(refused_adjust_lists(&xml), []);
    }
}
