//! SmartArt: a diagram's data model built from its items, and the product's own layout,
//! quick style and color definitions, which PowerPoint lays the diagram out with.
//!
//! PowerPoint draws a diagram from the definitions the package carries, not from its own
//! by name, so the package carries complete ones. These are written from the layout
//! algorithms of ECMA-376 Part 1 §21.4 (snake, linear, cycle, text, space); each node
//! shows its item's text and its descendants' text as bullets.

use typecore_model::ids::guid as model_id;

use crate::node::Prop;

const A: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const DGM: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram""#;
const R: &str = r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

/// The layouts a SmartArt can take.
pub const LAYOUTS: &[&str] = &["list", "process", "cycle"];

/// A node's height as a share of its width (`list`, `process`).
const NODE_HEIGHT: f64 = 0.6;
/// The gap between `list` nodes, as a share of a node's width.
const LIST_SPACE: f64 = 0.1;
/// A `process` arrow's width as a share of a node's, and its height as a share of its
/// own width.
const ARROW_WIDTH: f64 = 0.25;
const ARROW_HEIGHT: f64 = 1.2;
/// A `cycle` node's width as a share of the diagram's.
const CYCLE_NODE: f64 = 0.25;
/// The text size every node shares, at most and at least, in points (`primFontSz`).
const FONT_MAX: f64 = 65.0;
const FONT_MIN: f64 = 5.0;
/// Each text margin as a share of the text size.
const MARGIN: f64 = 0.3;

/// The color definitions a SmartArt can take: each fills its nodes with one accent.
pub const COLORS: &[&str] = &[
    "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A layout node that shows its item's text and its descendants' text as bullets.
fn text_node(shape: &str) -> String {
    format!(
        r#"<dgm:layoutNode name="node" styleLbl="node1"><dgm:varLst><dgm:bulletEnabled val="1"/></dgm:varLst><dgm:alg type="tx"/><dgm:shape type="{shape}" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="desOrSelf" ptType="node"/><dgm:constrLst><dgm:constr type="tMarg" refType="primFontSz" fact="{MARGIN}"/><dgm:constr type="bMarg" refType="primFontSz" fact="{MARGIN}"/><dgm:constr type="lMarg" refType="primFontSz" fact="{MARGIN}"/><dgm:constr type="rMarg" refType="primFontSz" fact="{MARGIN}"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" val="{FONT_MIN}" fact="NaN" max="NaN"/></dgm:ruleLst></dgm:layoutNode>"#
    )
}

const SPACE: &str = r#"<dgm:layoutNode name="space"><dgm:alg type="sp"/><dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst/><dgm:ruleLst/></dgm:layoutNode>"#;
fn arrow() -> String {
    format!(
        r#"<dgm:layoutNode name="arrow" styleLbl="sibTrans2D1"><dgm:alg type="tx"/><dgm:shape type="rightArrow" r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="h" refType="w" fact="{ARROW_HEIGHT}"/></dgm:constrLst><dgm:ruleLst/></dgm:layoutNode>"#
    )
}

/// The layout definition of `name`, one of [`LAYOUTS`], named under the product's SmartArt URN
/// `urn` (`{urn}/layout/{name}`).
pub fn layout(urn: &str, name: &str) -> Option<String> {
    let (category, algorithm, constraints, node, between) = match name {
        "list" => (
            "list",
            r#"<dgm:alg type="snake"><dgm:param type="grDir" val="tL"/><dgm:param type="flowDir" val="row"/><dgm:param type="contDir" val="sameDir"/><dgm:param type="off" val="ctr"/></dgm:alg>"#,
            format!(
                r#"<dgm:constr type="w" for="ch" forName="node" refType="w"/><dgm:constr type="h" for="ch" forName="node" refType="w" refFor="ch" refForName="node" fact="{NODE_HEIGHT}"/><dgm:constr type="w" for="ch" forName="space" refType="w" refFor="ch" refForName="node" fact="{LIST_SPACE}"/><dgm:constr type="sp" refType="w" refFor="ch" refForName="space"/><dgm:constr type="primFontSz" for="ch" forName="node" op="equ" val="{FONT_MAX}"/>"#
            ),
            text_node("rect"),
            SPACE.to_string(),
        ),
        "process" => (
            "process",
            r#"<dgm:alg type="lin"/>"#,
            format!(
                r#"<dgm:constr type="w" for="ch" forName="node" refType="w"/><dgm:constr type="h" for="ch" forName="node" refType="w" refFor="ch" refForName="node" fact="{NODE_HEIGHT}"/><dgm:constr type="w" for="ch" forName="arrow" refType="w" refFor="ch" refForName="node" fact="{ARROW_WIDTH}"/><dgm:constr type="primFontSz" for="ch" forName="node" op="equ" val="{FONT_MAX}"/>"#
            ),
            text_node("roundRect"),
            arrow(),
        ),
        "cycle" => (
            "cycle",
            r#"<dgm:alg type="cycle"><dgm:param type="stAng" val="0"/><dgm:param type="spanAng" val="360"/></dgm:alg>"#,
            format!(
                r#"<dgm:constr type="w" for="ch" forName="node" refType="w" fact="{CYCLE_NODE}"/><dgm:constr type="h" for="ch" forName="node" refType="w" refFor="ch" refForName="node"/><dgm:constr type="primFontSz" for="ch" forName="node" op="equ" val="{FONT_MAX}"/>"#
            ),
            text_node("ellipse"),
            String::new(),
        ),
        _ => return None,
    };
    let between = if between.is_empty() {
        String::new()
    } else {
        format!(
            r#"<dgm:forEach name="between" axis="followSib" ptType="sibTrans" cnt="1">{between}</dgm:forEach>"#
        )
    };
    Some(format!(
        r#"<dgm:layoutDef {DGM} {A} {R} uniqueId="{urn}/layout/{name}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="{category}" pri="100"/></dgm:catLst><dgm:layoutNode name="diagram"><dgm:varLst><dgm:dir/><dgm:resizeHandles val="exact"/></dgm:varLst>{algorithm}<dgm:shape r:blip=""><dgm:adjLst/></dgm:shape><dgm:presOf/><dgm:constrLst>{constraints}</dgm:constrLst><dgm:ruleLst/><dgm:forEach name="nodes" axis="ch" ptType="node">{node}{between}</dgm:forEach></dgm:layoutNode></dgm:layoutDef>"#
    ))
}

/// The style labels the layouts name.
const LABELS: &[&str] = &["node1", "sibTrans2D1", "bgShp"];

/// The quick style: shapes take the theme's first line and fill style, text the minor
/// font.
pub fn style(urn: &str) -> String {
    let labels: String = LABELS
        .iter()
        .map(|name| {
            format!(
                r#"<dgm:styleLbl name="{name}"><dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d><dgm:sp3d/><dgm:txPr/><dgm:style><a:lnRef idx="2"><a:scrgbClr r="0" g="0" b="0"/></a:lnRef><a:fillRef idx="1"><a:scrgbClr r="0" g="0" b="0"/></a:fillRef><a:effectRef idx="0"><a:scrgbClr r="0" g="0" b="0"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></dgm:style></dgm:styleLbl>"#
            )
        })
        .collect();
    format!(
        r#"<dgm:styleDef {DGM} {A} uniqueId="{urn}/quickstyle/simple"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="simple" pri="100"/></dgm:catLst><dgm:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></dgm:scene3d>{labels}</dgm:styleDef>"#
    )
}

/// The color definition that fills nodes with `accent`, one of [`COLORS`].
pub fn colors(urn: &str, accent: &str) -> Option<String> {
    if !COLORS.contains(&accent) {
        return None;
    }
    let solid = format!(r#"<a:schemeClr val="{accent}"/>"#);
    let tint = format!(r#"<a:schemeClr val="{accent}"><a:tint val="60000"/></a:schemeClr>"#);
    let light = r#"<a:schemeClr val="lt1"/>"#;
    let dark = r#"<a:schemeClr val="dk1"/>"#;
    let label = |name: &str, fill: &str, line: &str, text: &str| {
        format!(
            r#"<dgm:styleLbl name="{name}"><dgm:fillClrLst meth="repeat">{fill}</dgm:fillClrLst><dgm:linClrLst meth="repeat">{line}</dgm:linClrLst><dgm:effectClrLst/><dgm:txLinClrLst/><dgm:txFillClrLst meth="repeat">{text}</dgm:txFillClrLst><dgm:txEffectClrLst/></dgm:styleLbl>"#
        )
    };
    let labels = [
        label("node1", &solid, light, light),
        label("sibTrans2D1", &tint, &tint, light),
        label("bgShp", &tint, &tint, dark),
    ]
    .concat();
    Some(format!(
        r#"<dgm:colorsDef {DGM} {A} uniqueId="{urn}/colors/{accent}"><dgm:title val=""/><dgm:desc val=""/><dgm:catLst><dgm:cat type="{accent}" pri="100"/></dgm:catLst>{labels}</dgm:colorsDef>"#
    ))
}

/// A point's text body.
fn text(t: &str) -> String {
    let run = if t.is_empty() {
        r#"<a:endParaRPr lang="en-US"/>"#.to_string()
    } else {
        format!("<a:r><a:t>{}</a:t></a:r>", escape(t))
    };
    format!("<dgm:t><a:bodyPr/><a:lstStyle/><a:p>{run}</a:p></dgm:t>")
}

/// One item: its text and its sub-items.
pub struct Item {
    pub text: String,
    pub items: Vec<Item>,
}

/// Items from the `items` prop: strings, or `{ text, items }`.
pub fn items(value: &Prop) -> Result<Vec<Item>, String> {
    let Prop::List(list) = value else {
        return Err("items is a list".into());
    };
    list.iter()
        .map(|v| match v {
            Prop::String(s) => Ok(Item {
                text: s.clone(),
                items: Vec::new(),
            }),
            Prop::Number(n) => Ok(Item {
                text: format!("{n}"),
                items: Vec::new(),
            }),
            Prop::Object(o) => {
                let text = match o.get("text") {
                    Some(Prop::String(s)) => s.clone(),
                    _ => return Err("an item object has a text".into()),
                };
                let items = match o.get("items") {
                    Some(v) => items(v)?,
                    None => Vec::new(),
                };
                Ok(Item { text, items })
            }
            _ => Err("an item is a string or { text, items }".into()),
        })
        .collect()
}

/// The data model of a diagram keyed `key` with `items`, laid out by `layout` in
/// `accent`.
pub fn data(urn: &str, key: &str, layout: &str, accent: &str, items: &[Item]) -> String {
    let doc = model_id(&format!("{key}/doc"));
    let mut points = vec![format!(
        r#"<dgm:pt modelId="{doc}" type="doc"><dgm:prSet loTypeId="{urn}/layout/{layout}" loCatId="{layout}" qsTypeId="{urn}/quickstyle/simple" qsCatId="simple" csTypeId="{urn}/colors/{accent}" csCatId="{accent}"/><dgm:spPr/>{}</dgm:pt>"#,
        text("")
    )];
    let mut connections = Vec::new();
    fn walk(
        key: &str,
        parent: &str,
        path: &str,
        items: &[Item],
        points: &mut Vec<String>,
        connections: &mut Vec<String>,
    ) {
        for (i, item) in items.iter().enumerate() {
            let here = format!("{path}/{i}");
            let node = model_id(&format!("{key}{here}"));
            let par = model_id(&format!("{key}{here}/par"));
            let sib = model_id(&format!("{key}{here}/sib"));
            let cxn = model_id(&format!("{key}{here}/cxn"));
            points.push(format!(
                r#"<dgm:pt modelId="{node}"><dgm:prSet/><dgm:spPr/>{}</dgm:pt>"#,
                text(&item.text)
            ));
            points.push(format!(r#"<dgm:pt modelId="{par}" type="parTrans" cxnId="{cxn}"><dgm:prSet/><dgm:spPr/>{}</dgm:pt>"#, text("")));
            points.push(format!(r#"<dgm:pt modelId="{sib}" type="sibTrans" cxnId="{cxn}"><dgm:prSet/><dgm:spPr/>{}</dgm:pt>"#, text("")));
            connections.push(format!(
                r#"<dgm:cxn modelId="{cxn}" srcId="{parent}" destId="{node}" srcOrd="{i}" destOrd="0" parTransId="{par}" sibTransId="{sib}"/>"#
            ));
            walk(key, &node, &here, &item.items, points, connections);
        }
    }
    walk(key, &doc, "", items, &mut points, &mut connections);
    format!(
        r#"<dgm:dataModel {DGM} {A}><dgm:ptLst>{}</dgm:ptLst><dgm:cxnLst>{}</dgm:cxnLst><dgm:bg/><dgm:whole/></dgm:dataModel>"#,
        points.concat(),
        connections.concat()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::object;

    const URN: &str = "urn:example/smartart";

    #[test]
    fn items_read_strings_and_nested_objects() {
        let prop = Prop::List(vec![
            "a".into(),
            object([
                ("text", "b".into()),
                ("items", Prop::List(vec!["c".into()])),
            ]),
        ]);
        let items = items(&prop).unwrap();
        assert_eq!(items[1].text, "b");
        assert_eq!(items[1].items[0].text, "c");
        assert!(super::items(&Prop::List(vec![object([("items", Prop::List(vec![]))])])).is_err());
        assert!(super::items(&Prop::Bool(true)).is_err());
    }

    #[test]
    fn a_sub_item_hangs_from_its_item_and_ids_are_stable() {
        let items = vec![Item {
            text: "a & b".into(),
            items: vec![Item {
                text: "c".into(),
                items: Vec::new(),
            }],
        }];
        let xml = data(URN, "k", "list", "accent1", &items);
        assert_eq!(xml, data(URN, "k", "list", "accent1", &items));
        assert_ne!(model_id("k/0"), model_id("k/1"));
        let item = model_id("k/0");
        let sub = model_id("k/0/0");
        assert!(
            xml.contains(&format!(r#"srcId="{item}" destId="{sub}""#)),
            "{xml}"
        );
        assert!(xml.contains("<a:t>a &amp; b</a:t>"), "{xml}");
    }

    #[test]
    fn only_known_layouts_and_colors_have_definitions() {
        for name in LAYOUTS {
            assert!(layout(URN, name).is_some());
        }
        assert!(layout(URN, "pyramid").is_none());
        assert!(colors(URN, "accent6").is_some());
        assert!(colors(URN, "dk1").is_none());
    }
}
