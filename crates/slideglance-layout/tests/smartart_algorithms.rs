//! Each SmartArt algorithm laid out from a layout definition written for it: where it puts
//! the nodes by the rules `slideglance_layout::smartart` documents (the REA evidence in each
//! module), on small definitions whose numbers can be checked by hand.

use slideglance_layout::smartart::{PathCmd, Shape, TextNeed, lay_out};
use slideglance_model::read_part;
use slideglance_model::schema::dgm;

const NS: &str = r#"xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// One item: its text and its children.
struct It(&'static str, Vec<It>);

fn leaf(t: &'static str) -> It {
    It(t, Vec::new())
}

/// A data model of `items` under the doc point; an item whose text starts with `*` is an
/// assistant.
fn data(items: &[It]) -> dgm::DataModelRoot {
    let mut pts = vec![
        r#"<dgm:pt modelId="doc" type="doc"><dgm:t><a:bodyPr/><a:p/></dgm:t></dgm:pt>"#.to_string(),
    ];
    let mut cxns = Vec::new();
    fn walk(parent: &str, items: &[It], pts: &mut Vec<String>, cxns: &mut Vec<String>) {
        for (i, It(text, kids)) in items.iter().enumerate() {
            let id = format!("{parent}.{i}");
            let (kind, text) = match text.strip_prefix('*') {
                Some(t) => (r#" type="asst""#, t),
                None => ("", *text),
            };
            pts.push(format!(
                r#"<dgm:pt modelId="{id}"{kind}><dgm:t><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></dgm:t></dgm:pt>"#
            ));
            pts.push(format!(
                r#"<dgm:pt modelId="{id}p" type="parTrans" cxnId="{id}c"/>"#
            ));
            pts.push(format!(
                r#"<dgm:pt modelId="{id}s" type="sibTrans" cxnId="{id}c"/>"#
            ));
            cxns.push(format!(
                r#"<dgm:cxn modelId="{id}c" srcId="{parent}" destId="{id}" srcOrd="{i}" destOrd="0" parTransId="{id}p" sibTransId="{id}s"/>"#
            ));
            walk(&id, kids, pts, cxns);
        }
    }
    walk("doc", items, &mut pts, &mut cxns);
    let xml = format!(
        r#"<dgm:dataModel {NS}><dgm:ptLst>{}</dgm:ptLst><dgm:cxnLst>{}</dgm:cxnLst></dgm:dataModel>"#,
        pts.concat(),
        cxns.concat()
    );
    read_part(xml.as_bytes()).unwrap()
}

fn def(root: &str) -> dgm::DiagramDefinition {
    let xml = format!(r#"<dgm:layoutDef {NS}>{root}</dgm:layoutDef>"#);
    read_part(xml.as_bytes()).unwrap()
}

fn run(items: &[It], root: &str, w: f64, h: f64) -> Vec<Shape> {
    lay_out(&data(items), &def(root), w, h, &mut |_| {
        TextNeed::fitting(true)
    })
    .unwrap()
    .shapes
}

fn boxes(shapes: &[Shape], name: &str) -> Vec<(i64, i64, i64, i64)> {
    shapes
        .iter()
        .filter(|s| s.name == name)
        .map(|s| (s.frame.x, s.frame.y, s.frame.cx, s.frame.cy))
        .collect()
}

/// A text node 1000 by 500 EMU (sizes in millimetres for the definition: 1 mm is 36000).
const NODE: &str = r#"<dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode>"#;

fn three() -> Vec<It> {
    vec![leaf("A"), leaf("B"), leaf("C")]
}

#[test]
fn snake_breaks_lines_at_a_fixed_count_and_grows_from_the_top_right() {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="snake"><dgm:param type="bkpt" val="fixed"/><dgm:param type="bkPtFixedVal" val="2"/><dgm:param type="grDir" val="tR"/><dgm:param type="off" val="off"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="5"/><dgm:constr type="sp" val="1"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node">{NODE}</dgm:forEach></dgm:layoutNode>"#
    );
    let shapes = run(&three(), &root, 3_600_000.0, 3_600_000.0);
    let b = boxes(&shapes, "n");
    // Two in the first line `sp` apart, the third below them, right-aligned: the block
    // is 756000 by 396000 centred in the frame.
    let (x0, y0) = ((3_600_000 - 756_000) / 2, (3_600_000 - 396_000) / 2);
    assert_eq!(b[0], (x0 + 396_000, y0, 360_000, 180_000));
    assert_eq!(b[1], (x0, y0, 360_000, 180_000));
    assert_eq!(b[2], (x0 + 396_000, y0 + 216_000, 360_000, 180_000));
}

#[test]
fn snake_shrinks_by_the_shared_search_when_a_line_cannot_hold_a_node() {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="snake"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w" fact="2"/><dgm:constr type="h" for="ch" forName="n" refType="w" refFor="ch" refForName="n" fact="0.1"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node">{NODE}</dgm:forEach></dgm:layoutNode>"#
    );
    let shapes = run(&[leaf("A")], &root, 1_000_000.0, 1_000_000.0);
    // Twice the frame's width: the first probe, 1/2, fits exactly and every probe above it
    // fails, so 1/2 is kept.
    assert_eq!(boxes(&shapes, "n")[0].2, 1_000_000);
    let shapes = run(
        &[leaf("A")],
        &root.replace(r#"fact="2""#, r#"fact="3""#),
        1_000_000.0,
        1_000_000.0,
    );
    // Three times: 1/2 fails and 1/4 fits, so eleven probes reach 682/2048.
    assert_eq!(
        boxes(&shapes, "n")[0].2,
        (3_000_000.0 * 682.0 / 2048.0) as i64
    );
}

#[test]
fn lin_runs_from_the_right_and_centres_across() {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromR"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="5"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node">{NODE}</dgm:forEach></dgm:layoutNode>"#
    );
    let shapes = run(&three(), &root, 1_800_000.0, 1_000_000.0);
    let b = boxes(&shapes, "n");
    let x0 = (1_800_000 - 1_080_000) / 2;
    let y = (1_000_000 - 180_000) / 2;
    assert_eq!(b[0], (x0 + 720_000, y, 360_000, 180_000));
    assert_eq!(b[2], (x0, y, 360_000, 180_000));
}

#[test]
fn choose_picks_the_branch_by_count() {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:choose><dgm:if func="cnt" axis="ch" ptType="node" op="gte" val="3"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg></dgm:if><dgm:else><dgm:alg type="lin"/></dgm:else></dgm:choose><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="5"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node">{NODE}</dgm:forEach></dgm:layoutNode>"#
    );
    let down = boxes(&run(&three(), &root, 3_600_000.0, 3_600_000.0), "n");
    assert_eq!(down[0].0, down[1].0);
    assert!(down[1].1 > down[0].1);
    let across = boxes(
        &run(&[leaf("A"), leaf("B")], &root, 3_600_000.0, 3_600_000.0),
        "n",
    );
    assert_eq!(across[0].1, across[1].1);
}

#[test]
fn for_each_steps_and_starts_from_the_end() {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="5"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node" st="-1" step="-2">{NODE}</dgm:forEach></dgm:layoutNode>"#
    );
    let shapes = run(
        &[leaf("A"), leaf("B"), leaf("C"), leaf("D")],
        &root,
        3_600_000.0,
        3_600_000.0,
    );
    let texts: Vec<String> = shapes
        .iter()
        .map(|s| s.text.as_ref().unwrap().paragraphs[0].text.clone())
        .collect();
    assert_eq!(texts, ["D", "B"]);
}

/// An organisation chart: each node's composite box over its children's hierChild.
fn org() -> String {
    r#"<dgm:layoutNode name="root"><dgm:alg type="hierChild"/><dgm:constrLst><dgm:constr type="w" for="des" forName="box" val="10"/><dgm:constr type="h" for="des" forName="box" val="5"/><dgm:constr type="sibSp" for="des" forName="kids" val="2"/><dgm:constr type="sp" for="des" forName="sub" val="3"/><dgm:constr type="sibSp" val="2"/></dgm:constrLst><dgm:forEach name="each" axis="ch" ptType="node"><dgm:layoutNode name="sub"><dgm:alg type="hierRoot"/><dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:forEach ref="each"/></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#.to_string()
}

#[test]
fn hier_root_centres_its_children_under_it() {
    let items = [It("Boss", vec![leaf("A"), leaf("B")])];
    let shapes = run(&items, &org(), 3_600_000.0, 3_600_000.0);
    let b = boxes(&shapes, "box");
    assert_eq!(b.len(), 3);
    let (boss, a, bb) = (b[0], b[1], b[2]);
    // The children are 360000 wide with 72000 between them; the boss sits over their middle,
    // 108000 above them.
    assert_eq!(bb.0 - a.0, 360_000 + 72_000);
    assert_eq!(a.1 - boss.1, 180_000 + 108_000);
    assert_eq!(boss.0 + boss.2 / 2, (a.0 + bb.0 + bb.2) / 2);
}

#[test]
fn hier_child_packs_subtrees_by_their_outlines() {
    // A's subtree is two boxes wide under A's box; B's lone box faces only A's box, so it
    // keeps 72000 from that box and tucks in over A2.
    let items = [It("A", vec![leaf("A1"), leaf("A2")]), leaf("B")];
    let shapes = run(&items, &org(), 7_200_000.0, 3_600_000.0);
    let b = boxes(&shapes, "box");
    let (a, a2, bx) = (b[0], b[2], b[3]);
    assert_eq!(bx.0, a.0 + a.2 + 72_000);
    assert!(bx.0 < a2.0 + a2.2);
}

#[test]
fn hier_root_puts_assistants_before_the_children() {
    let items = [It("Boss", vec![leaf("*Aid"), leaf("A")])];
    let root = org().replace(
        r#"<dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:forEach ref="each"/></dgm:layoutNode>"#,
        r#"<dgm:layoutNode name="aids"><dgm:alg type="hierChild"/><dgm:forEach axis="ch" ptType="asst"><dgm:layoutNode name="sub"><dgm:alg type="hierRoot"/><dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode><dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:forEach axis="ch" ptType="nonAsst"><dgm:layoutNode name="sub"><dgm:alg type="hierRoot"/><dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#,
    );
    let shapes = run(&items, &root, 3_600_000.0, 3_600_000.0);
    let b = boxes(&shapes, "box");
    let (boss, aid, a) = (b[0], b[1], b[2]);
    assert_eq!(aid.1 - boss.1, 180_000 + 108_000);
    assert_eq!(a.1 - aid.1, 180_000 + 108_000);
}

#[test]
fn pyra_stacks_levels_in_a_triangle() {
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="pyra"/><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="lvl" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="trapezoid"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(&three(), root, 3_000_000.0, 3_000_000.0);
    let b = boxes(&shapes, "lvl");
    // Three levels of a third each, each as wide as the triangle at its foot.
    assert_eq!(b[0], (1_000_000, 0, 1_000_000, 1_000_000));
    assert_eq!(b[1], (500_000, 1_000_000, 2_000_000, 1_000_000));
    assert_eq!(b[2], (0, 2_000_000, 3_000_000, 1_000_000));
    // The middle level's slant: a quarter of its height on each side, of 1000000.
    assert_eq!(shapes[1].adjust, vec![("adj".to_string(), 50_000)]);
}

#[test]
fn composite_places_children_by_their_constraints_and_shrinks_them() {
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="l" for="ch" forName="a" val="0"/><dgm:constr type="t" for="ch" forName="a" val="0"/><dgm:constr type="w" for="ch" forName="a" refType="w" fact="0.5"/><dgm:constr type="h" for="ch" forName="a" refType="h"/><dgm:constr type="ctrX" for="ch" forName="b" refType="w" fact="0.75"/><dgm:constr type="ctrY" for="ch" forName="b" refType="h" fact="0.5"/><dgm:constr type="w" for="ch" forName="b" refType="w" fact="0.25"/><dgm:constr type="h" for="ch" forName="b" refType="h" fact="0.5"/></dgm:constrLst><dgm:layoutNode name="a" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rect"/></dgm:layoutNode><dgm:layoutNode name="b" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="ellipse"/></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 4_000_000.0, 2_000_000.0);
    assert_eq!(boxes(&shapes, "a")[0], (0, 0, 2_000_000, 2_000_000));
    assert_eq!(
        boxes(&shapes, "b")[0],
        (2_500_000, 500_000, 1_000_000, 1_000_000)
    );
}

#[test]
fn cycle_connectors_lie_between_neighbours() {
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="cycle"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="10"/><dgm:constr type="w" for="ch" forName="c" val="3"/><dgm:constr type="h" for="ch" forName="c" val="2"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="ellipse"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1" hideLastTrans="0"><dgm:layoutNode name="c" styleLbl="sibTrans2D1"><dgm:alg type="conn"/><dgm:shape type="rightArrow"/></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(
        &[leaf("A"), leaf("B"), leaf("C"), leaf("D")],
        root,
        3_600_000.0,
        3_600_000.0,
    );
    let n = boxes(&shapes, "n");
    let c: Vec<&Shape> = shapes.iter().filter(|s| s.name == "c").collect();
    assert_eq!(c.len(), 4);
    // The first connector goes from the top node to the right one: down and to the right.
    let first = c[0];
    assert!((first.rotation - 45.0).abs() < 1e-6, "{}", first.rotation);
    let mid = |b: (i64, i64, i64, i64)| (b.0 + b.2 / 2, b.1 + b.3 / 2);
    let (a, b) = (mid(n[0]), mid(n[1]));
    let at = mid((first.frame.x, first.frame.y, first.frame.cx, first.frame.cy));
    assert!((at.0 - (a.0 + b.0) / 2).abs() <= 1 && (at.1 - (a.1 + b.1) / 2).abs() <= 1);
    assert_eq!(first.frame.cx, 108_000);
}

#[test]
fn hierarchy_connectors_are_bent_lines_from_parent_to_child() {
    let root = org().replace(
        r#"<dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:forEach ref="each"/></dgm:layoutNode>"#,
        r#"<dgm:layoutNode name="kids"><dgm:alg type="hierChild"/><dgm:forEach axis="ch" ptType="node"><dgm:forEach axis="precedSib" ptType="parTrans" st="-1" cnt="1"><dgm:layoutNode name="line"><dgm:alg type="conn"><dgm:param type="dim" val="1D"/><dgm:param type="connRout" val="bend"/><dgm:param type="endSty" val="noArr"/><dgm:param type="srcNode" val="box"/><dgm:param type="dstNode" val="box"/></dgm:alg><dgm:shape type="conn"/></dgm:layoutNode></dgm:forEach><dgm:layoutNode name="sub"><dgm:alg type="hierRoot"/><dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#,
    );
    let items = [It("Boss", vec![leaf("A"), leaf("B")])];
    let shapes = run(&items, &root, 3_600_000.0, 3_600_000.0);
    let lines: Vec<&Shape> = shapes.iter().filter(|s| s.name == "line").collect();
    assert_eq!(lines.len(), 2);
    // PowerPoint writes each as a custom geometry: down from the boss's foot, across at
    // half the gap, down to the child's top (measurement `hier-small-hang`).
    for l in &lines {
        assert_eq!(l.preset, "");
        assert!(l.line.is_some());
        assert_eq!(l.rotation, 0.0);
        let path = l.path.as_ref().unwrap();
        assert_eq!(path.len(), 4);
        assert!(matches!(path[1], PathCmd::Line(_, y) if y == 54_000.0));
    }
    // Their box spans the 108000 between the boss's foot and the children's tops.
    assert_eq!(lines[0].frame.cy, 108_000);
}

#[test]
fn a_text_node_its_rule_lets_grow_is_as_tall_as_its_text_and_a_font_rule_lowers_it() {
    // A column (`lin` from the top) holding one text node 10 mm tall whose text needs
    // 40000 EMU a point; the column's rule lowers the font until the grown node fits.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="10"/><dgm:constr type="primFontSz" for="ch" forName="n" val="65"/><dgm:constr type="tMarg" for="ch" forName="n" val="0"/><dgm:constr type="bMarg" for="ch" forName="n" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="n" val="5"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let mut asked = 0;
    let shapes = lay_out(
        &data(&[leaf("A")]),
        &def(root),
        3_600_000.0,
        1_000_000.0,
        &mut |fit| {
            asked += 1;
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let height = pt * 40_000.0;
            TextNeed {
                fits: height <= fit.height,
                height,
            }
        },
    )
    .unwrap()
    .shapes;
    let n = boxes(&shapes, "n")[0];
    // 25 pt is the largest whole size whose 1000000 EMU of text fits the column.
    assert_eq!(n.3, 1_000_000);
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 2500);
    assert!(asked < 200, "{asked} measurements");
}

#[test]
fn a_box_is_truncated_toward_zero_where_it_sits_above_or_left_of_the_frame() {
    // A node 10 mm wide placed 0.00001 mm (0.36 EMU) before the frame's left edge: PowerPoint
    // writes 0, not -1 (built-in `matrix1`: a tile turned about the centre of a box whose
    // origin is -677333.33 is written -677333).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="l" for="ch" forName="n" val="-0.00001"/><dgm:constr type="t" for="ch" forName="n" val="0"/><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="10"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 3_600_000.0, 1_000_000.0);
    let n = boxes(&shapes, "n")[0];
    assert_eq!((n.0, n.2), (0, 360_000));
}

#[test]
fn a_text_node_whose_rules_run_in_order_grows_only_as_far_as_its_text_needs() {
    // The rules of `process1`: the font down to 18 pt, the height to 1.5 times what the
    // constraints gave, the font to 5 pt, the height without bound. The text needs 25000
    // EMU a point in a box 10 mm (360000 EMU) tall, so 18 pt does not fit: the height is
    // searched between 360000 and 540000 and keeps the least growth that fits, 450000, and
    // the font stays at 18 pt.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="h" val="10"/><dgm:constr type="primFontSz" val="65"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" val="18"/><dgm:rule type="h" fact="1.5"/><dgm:rule type="primFontSz" val="5"/><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[leaf("A")]),
        &def(root),
        3_600_000.0,
        2_000_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let height = pt * 25_000.0;
            TextNeed {
                fits: height <= fit.height + 1e-6,
                height,
            }
        },
    )
    .unwrap()
    .shapes;
    let n = boxes(&shapes, "n")[0];
    assert_eq!(n.3, 450_000);
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 1800);
}

#[test]
fn nodes_one_font_constraint_sizes_share_a_text_size() {
    // `primFontSz` 65 written once for both children: the text size is chosen for the pair,
    // so the short word takes the size the long one fits at (built-in `hierarchy4`: the four
    // first-level boxes all take 46 pt although "Plan" alone would fit 60).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="10"/><dgm:constr type="primFontSz" for="ch" forName="n" val="65"/><dgm:constr type="lMarg" for="ch" forName="n" val="0"/><dgm:constr type="rMarg" for="ch" forName="n" val="0"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[leaf("A"), leaf("BBBB")]),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let chars = fit.paragraphs[0].text.chars().count() as f64;
            TextNeed {
                fits: chars * pt * 10_000.0 <= fit.width + 1e-6,
                height: 0.0,
            }
        },
    )
    .unwrap()
    .shapes;
    let size = |i: usize| shapes[i].text.as_ref().unwrap().paragraphs[0].size;
    assert_eq!((size(0), size(1)), (900, 900));
}

#[test]
fn a_row_a_rule_lets_grow_sets_the_width_of_the_boxes_around_it_and_scales_what_the_list_wrote_for_them()
 {
    // Two columns under a `lin`: each holds a box, and a row of two boxes whose width the
    // row's own rule leaves open. The box over the row is at least as wide as the row's
    // content, the columns are as wide as that, and the widths the root's list wrote for the
    // boxes in the rows scale with the root's search (built-in `hierarchy4`: the second-row
    // boxes are 463/4096 of the frame wide and the first-row box twice that and a gap).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="col" refType="w"/><dgm:constr type="w" for="des" forName="row" refType="w"/><dgm:constr type="w" for="des" forName="top" refType="w"/><dgm:constr type="w" for="des" forName="low" refType="w"/><dgm:constr type="w" for="des" forName="gap" refType="w" fact="0.1"/><dgm:constr type="h" for="des" ptType="node" val="10"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr op="gte" type="w" for="ch" forName="top" refType="w" refFor="ch" refForName="row"/></dgm:constrLst><dgm:layoutNode name="top" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="row"><dgm:alg type="lin"/><dgm:ruleLst><dgm:rule type="w" val="INF"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="low" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1"><dgm:layoutNode name="gap"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1"><dgm:layoutNode name="gap"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let items = [
        It("P", vec![leaf("a"), leaf("b")]),
        It("Q", vec![leaf("c"), leaf("d")]),
    ];
    let shapes = lay_out(
        &data(&items),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |_| TextNeed::fitting(true),
    )
    .unwrap()
    .shapes;
    let tops = boxes(&shapes, "top");
    let lows = boxes(&shapes, "low");
    assert_eq!(tops.len(), 2);
    assert_eq!(lows.len(), 4);
    // The lower boxes all have one width, the scaled frame width; the top box spans its two
    // lower boxes and the gap between them.
    let low = lows[0].2;
    assert!(lows.iter().all(|l| l.2 == low));
    assert!(tops[0].2 >= 2 * low);
    assert!(tops[0].2 + tops[1].2 <= 7_200_000);
    // They are scaled to fit, not left at the frame width.
    assert!(low < 7_200_000 / 2);
}

#[test]
fn a_height_a_list_carries_down_by_reference_is_read_after_the_box_it_refers_to_is_scaled() {
    // `userH` carries the height of the top box down to the boxes below it; the column's
    // search shrinks the top box, and the lower box takes the shrunk height (built-in
    // `hierarchy4`: the second row is as tall as the first once the column is scaled).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="col" refType="w"/><dgm:constr type="h" for="des" forName="top" refType="h"/><dgm:constr type="userH" for="des" ptType="node" refType="h" refFor="des" refForName="top"/><dgm:constr type="w" for="des" ptType="node" refType="w"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:layoutNode name="top" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="low" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="userH"/><dgm:constr type="h" refType="userH"/></dgm:constrLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(&[It("P", vec![leaf("a")])], root, 7_200_000.0, 3_600_000.0);
    let (top, low) = (boxes(&shapes, "top")[0], boxes(&shapes, "low")[0]);
    assert!(top.3 < 3_600_000, "the column scales the top box");
    assert_eq!(top.3, low.3);
}

#[test]
fn a_curved_connector_between_ring_nodes_is_the_ring_arc_from_node_outline_to_node_outline() {
    // Four square nodes 20 mm wide on a ring, curved connectors 10 mm tall between them
    // (built-in `cycle1`): each connector is a `circularArrow` on the ring circle's box
    // grown by half its thickness and its head's width, running from where the circle
    // leaves one node to where it enters the next.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="cycle"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="20"/><dgm:constr type="h" for="ch" forName="n" val="20"/><dgm:constr type="w" for="ch" ptType="sibTrans" val="10"/><dgm:constr type="h" for="ch" ptType="sibTrans" val="10"/><dgm:constr type="sibSp" val="3"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1" hideLastTrans="false"><dgm:layoutNode name="c" styleLbl="node1"><dgm:alg type="conn"><dgm:param type="connRout" val="curve"/><dgm:param type="begPts" val="radial"/><dgm:param type="endPts" val="radial"/></dgm:alg><dgm:shape type="conn"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="begPad" val="0"/><dgm:constr type="endPad" val="0"/></dgm:constrLst></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let items = [leaf("A"), leaf("B"), leaf("C"), leaf("D")];
    let shapes = run(&items, root, 7_200_000.0, 7_200_000.0);
    let arcs: Vec<&Shape> = shapes.iter().filter(|s| s.name == "c").collect();
    assert_eq!(arcs.len(), 4);
    for a in &arcs {
        assert_eq!(a.preset, "circularArrow");
        assert_eq!(a.frame.cx, a.frame.cy);
        assert!(((a.frame.x * 2 + a.frame.cx) / 2 - 3_600_000).abs() <= 1);
    }
    // The arrows are a quarter turn apart.
    let tail: Vec<i64> = arcs
        .iter()
        .map(|a| a.adjust.iter().find(|(n, _)| n == "adj4").unwrap().1)
        .collect();
    for pair in tail.windows(2) {
        assert!((pair[1] - pair[0]).rem_euclid(21_600_000) - 5_400_000 <= 1);
    }
}

#[test]
fn an_equal_font_constraint_that_reads_another_nodes_size_joins_its_group() {
    // `n1` is set to 65 and `n2` is tied to `n1`'s size, each with `op="equ"`: the pair
    // takes one text size, the largest the longer word fits at (built-in `opposingideas`:
    // the second child text takes the first's 61 pt).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" ptType="node" val="10"/><dgm:constr type="h" for="ch" ptType="node" val="10"/><dgm:constr op="equ" type="primFontSz" for="des" forName="n1" val="65"/><dgm:constr op="equ" type="primFontSz" for="des" forName="n2" refType="primFontSz" refFor="des" refForName="n1"/><dgm:constr type="lMarg" for="des" ptType="node" val="0"/><dgm:constr type="rMarg" for="des" ptType="node" val="0"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="lin"/><dgm:layoutNode name="n1" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode><dgm:layoutNode name="n2" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="ch" ptType="node"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[It("A", vec![leaf("LONGLONGLONGLONG")])]),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let chars = if fit.paragraphs[0].text.is_empty() {
                0.0
            } else {
                fit.paragraphs[0].text.chars().count() as f64
            };
            TextNeed {
                fits: chars * pt * 10_000.0 <= fit.width + 1e-6,
                height: 0.0,
            }
        },
    )
    .unwrap()
    .shapes;
    let size = |name: &str| {
        shapes
            .iter()
            .find(|s| s.name == name)
            .and_then(|s| s.text.as_ref())
            .map(|t| t.paragraphs[0].size)
    };
    assert_eq!(size("n1"), size("n2"));
    assert!(size("n1").is_some());
}

#[test]
fn a_font_capped_by_lte_against_another_node_takes_the_size_that_node_ends_with() {
    // The child text is set to 65 pt but no larger than its parent text's size, and the
    // parent's long word fits only a small size: the child takes the parent's fitted size,
    // not the 65 the parent started from (built-in `pieprocess`: `Child` against `Parent`).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" ptType="node" val="10"/><dgm:constr type="h" for="ch" ptType="node" val="10"/><dgm:constr type="primFontSz" for="des" forName="p" val="65"/><dgm:constr type="primFontSz" for="des" forName="c" val="65"/><dgm:constr op="lte" type="primFontSz" for="des" forName="c" refType="primFontSz" refFor="des" refForName="p"/><dgm:constr type="lMarg" for="des" ptType="node" val="0"/><dgm:constr type="rMarg" for="des" ptType="node" val="0"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="lin"/><dgm:layoutNode name="p" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="ch" ptType="node"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode><dgm:layoutNode name="c" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[It("A", vec![leaf("LONGLONGLONGLONG")])]),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let chars = if fit.paragraphs[0].text.is_empty() {
                0.0
            } else {
                fit.paragraphs[0].text.chars().count() as f64
            };
            TextNeed {
                fits: chars * pt * 10_000.0 <= fit.width + 1e-6,
                height: 0.0,
            }
        },
    )
    .unwrap()
    .shapes;
    let size = |name: &str| {
        shapes
            .iter()
            .find(|s| s.name == name)
            .and_then(|s| s.text.as_ref())
            .map(|t| t.paragraphs[0].size)
    };
    let (p, c) = (size("p").unwrap(), size("c").unwrap());
    assert!(p < 6500);
    assert_eq!(c, p);
}

#[test]
fn a_value_a_node_derives_from_its_children_is_read_after_the_list_has_sized_them() {
    // `userA` is half the height of child `b`, which the list sets; a margin of the text
    // child reads `userA` (2.834 points a millimetre): the margin follows `b`'s height,
    // not the node's own (built-in `arrow2`: `userA` from the bullet's height).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="b" val="10"/><dgm:constr type="h" for="ch" forName="b" val="20"/><dgm:constr type="l" for="ch" forName="b" val="0"/><dgm:constr type="t" for="ch" forName="b" val="0"/><dgm:constr type="w" for="ch" forName="t" val="40"/><dgm:constr type="h" for="ch" forName="t" val="20"/><dgm:constr type="l" for="ch" forName="t" val="20"/><dgm:constr type="t" for="ch" forName="t" val="0"/><dgm:constr type="userA" refType="h" refFor="ch" refForName="b" fact="0.5"/><dgm:constr type="lMarg" for="ch" forName="t" refType="userA" fact="2.834"/></dgm:constrLst><dgm:layoutNode name="b" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="ellipse"/><dgm:presOf/></dgm:layoutNode><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="desOrSelf" ptType="node"/></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 3_600_000.0);
    let t = shapes.iter().find(|s| s.name == "t").unwrap();
    let left = t.text.as_ref().unwrap().insets[0];
    assert!((left - 359_918).abs() <= 200, "{left}");
}

#[test]
fn text_turning_with_a_quarter_turned_shape_takes_the_shapes_text_rectangle_in_its_frame() {
    // An arrow turned a quarter turn covers 10 by 40 mm; its label (`autoTxRot="grav"`) is
    // laid out in the arrow's own text rectangle, 40 mm along the arrow (built-in
    // `opposingideas`: the parent labels), not in the upright covering box.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="l" for="ch" forName="s" val="0"/><dgm:constr type="t" for="ch" forName="s" val="0"/><dgm:constr type="w" for="ch" forName="s" val="10"/><dgm:constr type="h" for="ch" forName="s" val="40"/><dgm:constr type="l" for="ch" forName="t" val="0"/><dgm:constr type="t" for="ch" forName="t" val="0"/><dgm:constr type="w" for="ch" forName="t" val="10"/><dgm:constr type="h" for="ch" forName="t" val="40"/></dgm:constrLst><dgm:layoutNode name="s" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rightArrow" rot="-90"><dgm:adjLst><dgm:adj idx="1" val="0.5"/><dgm:adj idx="2" val="0.5"/></dgm:adjLst></dgm:shape><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx"><dgm:param type="autoTxRot" val="grav"/></dgm:alg><dgm:shape type="rightArrow" rot="-90" hideGeom="true"><dgm:adjLst><dgm:adj idx="1" val="0.5"/><dgm:adj idx="2" val="0.5"/></dgm:adjLst></dgm:shape><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 3_600_000.0);
    let s = shapes.iter().find(|s| s.name == "s").unwrap();
    // The text rectangle is wider than tall, the arrow's, though the arrow covers a tall box.
    assert!(
        s.text_frame.cx > s.text_frame.cy,
        "{:?} {:?} {:?}",
        s.text_frame,
        s.frame,
        s.rotation
    );
    assert!(s.text_frame.cy < s.frame.cy);
}

#[test]
fn a_row_holding_only_a_space_does_not_hold_the_composites_content_off_its_middle() {
    // The composite centres its children's box in its own; a `lin` child that holds nothing
    // but a space has no room of its own (built-in `accentedpicture`: the picture narrower
    // than the frame stands in the middle although a row beside it spans the frame).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="p" val="20"/><dgm:constr type="h" for="ch" forName="p" val="20"/><dgm:constr type="l" for="ch" forName="p" val="0"/><dgm:constr type="t" for="ch" forName="p" val="0"/><dgm:constr type="w" for="ch" forName="row" refType="w"/><dgm:constr type="h" for="ch" forName="row" refType="h"/></dgm:constrLst><dgm:layoutNode name="p" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="row"><dgm:alg type="lin"/><dgm:shape/><dgm:presOf/><dgm:layoutNode name="gap"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 3_600_000.0);
    let p = boxes(&shapes, "p")[0];
    assert!(((p.0 * 2 + p.2) / 2 - 3_600_000).abs() <= 1, "{p:?}");
}

#[test]
fn a_top_read_from_a_bottom_and_a_height_takes_the_height_offset_with_it() {
    // `a` ends 40 mm down, is 20 mm tall less a 5 mm `hOff`, so it starts 25 mm down; `b`
    // starts where `a` does (built-in `target3`: the text beside a smaller ring starts at
    // the ring's top, which its `hOff` has moved).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="b" for="ch" forName="a" val="40"/><dgm:constr type="h" for="ch" forName="a" val="20"/><dgm:constr type="hOff" for="ch" forName="a" val="-5"/><dgm:constr type="l" for="ch" forName="a" val="0"/><dgm:constr type="w" for="ch" forName="a" val="10"/><dgm:constr type="t" for="ch" forName="b" refType="t" refFor="ch" refForName="a"/><dgm:constr type="l" for="ch" forName="b" val="20"/><dgm:constr type="w" for="ch" forName="b" val="10"/><dgm:constr type="h" for="ch" forName="b" val="10"/></dgm:constrLst><dgm:layoutNode name="a" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="b" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 3_600_000.0);
    let (a, b) = (boxes(&shapes, "a")[0], boxes(&shapes, "b")[0]);
    assert_eq!(a.1, b.1);
    assert_eq!(a.3, 540_000);
}
