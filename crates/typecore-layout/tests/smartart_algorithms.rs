//! Each SmartArt algorithm laid out from a layout definition written for it: where it puts
//! the nodes by the rules `typecore_layout::smartart` documents (the measurement in each
//! module), on small definitions whose numbers can be checked by hand.

use typecore_layout::smartart::{PathCmd, Shape, TextNeed, lay_out};
use typecore_model::schema::dgm;
use typecore_ooxml::read_fragment;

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
    read_fragment(xml.as_bytes()).unwrap()
}

fn def(root: &str) -> dgm::DiagramDefinition {
    let xml = format!(r#"<dgm:layoutDef {NS}>{root}</dgm:layoutDef>"#);
    read_fragment(xml.as_bytes()).unwrap()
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
    // 25 pt needs 1000000 EMU, which the growth steps reach at 1012500, past the column; 24 pt
    // needs 960000 and the steps reach 967500.
    assert_eq!(n.3, 967_500);
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 2400);
    // Each of the 41 sizes from 65 pt down to 24 pt grows the node by a search of about ten
    // probes.
    assert!(asked < 500, "{asked} measurements");
}

/// A column of one text node 3 mm tall whose text fits a size when the size is at most `limit`
/// pt, the node's font stepping down from `start` to 5 pt by its own rule and its margins
/// following the font (left half of it, right from the left).
fn fitted_column(start: f64, limit: f64) -> Vec<Shape> {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="3"/><dgm:constr type="primFontSz" for="ch" forName="n" val="{start}"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/><dgm:constr type="lMarg" refType="primFontSz" fact="0.5"/><dgm:constr type="rMarg" refType="lMarg"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#
    );
    lay_out(
        &data(&[leaf("A")]),
        &def(&root),
        3_600_000.0,
        1_000_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            TextNeed::fitting(pt <= limit)
        },
    )
    .unwrap()
    .shapes
}

#[test]
fn a_margin_set_from_another_keeps_the_font_size_the_halving_of_the_fit_ends_at() {
    // Text that fits up to 38 pt: PowerPoint tries 65, then halves 5 to 65 until the interval
    // is a point wide (35, 50, 42.5, 38.75, 36.875, 37.8125), each probe measured at its
    // size rounded to a whole point, and keeps 37.8125 (measurement `readings-fitm`). The
    // text is written at 38 pt and the left margin is half of that; the right margin is set
    // from the left one and keeps half of 37.8125.
    let shapes = fitted_column(65.0, 38.0);
    let text = shapes[0].text.as_ref().unwrap();
    assert_eq!(text.paragraphs[0].size, 3800);
    assert_eq!(text.insets[0], 241_300);
    assert_eq!(text.insets[2], 240_109);
}

#[test]
fn a_font_that_fits_where_the_search_starts_leaves_the_margins_alike() {
    let shapes = fitted_column(30.0, 38.0);
    let text = shapes[0].text.as_ref().unwrap();
    assert_eq!(text.paragraphs[0].size, 3000);
    assert_eq!(text.insets[0], 190_500);
    assert_eq!(text.insets[2], 190_500);
}

#[test]
fn a_text_that_fits_at_no_size_leaves_its_column_one_search_step_shorter() {
    // The text fits no size down to the rule's 5 pt: the column's children go through the shared
    // search once more, whose probes ask only for the boxes, so the node 3 mm (108000 EMU) tall
    // ends 1023/1024 as tall and keeps its width (measurement `readings-fit`, `fit-org-o-10`).
    let shapes = fitted_column(65.0, 4.0);
    let n = boxes(&shapes, "n")[0];
    assert_eq!((n.2, n.3), (3_600_000, 107_894));
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 500);
    // A text that fits keeps the node as its constraints give it.
    let shapes = fitted_column(65.0, 38.0);
    assert_eq!(boxes(&shapes, "n")[0].3, 108_000);
}

#[test]
fn a_text_node_grows_past_3556_mm_when_its_text_needs_it() {
    // A node 890 mm tall whose text needs 4400 mm: the doubling tries 1780 and 3560 mm, fits at
    // 7120, and the bisection of 3560 to 7120 ends at 4450 mm (measurement `readings-consts`,
    // `growcap-890-320`: PowerPoint grows such a node to 4561.25 mm).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="890"/><dgm:constr type="primFontSz" for="ch" forName="n" val="31"/><dgm:constr type="tMarg" for="ch" forName="n" val="0"/><dgm:constr type="bMarg" for="ch" forName="n" val="0"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let need = 4400.0 * 36_000.0;
    let shapes = lay_out(
        &data(&[leaf("A")]),
        &def(root),
        3_600_000.0,
        200_000_000.0,
        &mut |fit| TextNeed {
            fits: need <= fit.height,
            height: need,
        },
    )
    .unwrap()
    .shapes;
    assert_eq!(boxes(&shapes, "n")[0].3, 4450 * 36_000);
}

#[test]
fn a_text_the_measurement_cannot_set_does_not_grow_its_node() {
    // A measurement that answers no height at any height (a text it could not set) stops the
    // doubling at once: the node keeps the 10 mm its list gives it, and the text, fitting at no
    // size, leaves it one search step shorter.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="10"/><dgm:constr type="primFontSz" for="ch" forName="n" val="20"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let mut asked = 0;
    let shapes = lay_out(
        &data(&[leaf("A")]),
        &def(root),
        3_600_000.0,
        5_400_000.0,
        &mut |_| {
            asked += 1;
            TextNeed::fitting(false)
        },
    )
    .unwrap()
    .shapes;
    assert_eq!(boxes(&shapes, "n")[0].3, 359_648);
    assert!(asked < 100, "{asked} measurements");
}

#[test]
fn a_text_taller_than_any_drawing_holds_leaves_its_node_as_it_was() {
    // The text needs 10^18 EMU, past the longest length a drawing states (27273042316900): the
    // doubling stops before it within about fifty measurements, and the node keeps its 10 mm,
    // one search step shorter since its text fits at no size.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromL"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" val="10"/><dgm:constr type="h" for="ch" forName="n" val="10"/><dgm:constr type="primFontSz" for="ch" forName="n" val="20"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let need = 1e18;
    let mut asked = 0;
    let shapes = lay_out(
        &data(&[leaf("A")]),
        &def(root),
        3_600_000.0,
        5_400_000.0,
        &mut |fit| {
            asked += 1;
            TextNeed {
                fits: need <= fit.height,
                height: need,
            }
        },
    )
    .unwrap()
    .shapes;
    let n = boxes(&shapes, "n")[0];
    assert_eq!((n.2, n.3), (359_648, 360_000));
    assert!(asked < 100, "{asked} measurements");
}

/// A column holding a text node 40 mm wide at most (`userW` its parent gives) that starts at
/// `width` and has `rules` of its own, its text fitting a size when the width is at least
/// 46500 EMU a point; margins none.
fn ruled_node(width: &str, rules: &str, start: u32) -> Vec<Shape> {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/><dgm:param type="horzAlign" val="l"/></dgm:alg><dgm:constrLst><dgm:constr type="userW" for="ch" forName="n" val="40"/><dgm:constr type="h" for="ch" forName="n" val="33"/><dgm:constr type="primFontSz" for="ch" forName="n" val="{start}"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="userW"/>{width}<dgm:constr type="lMarg" val="0"/><dgm:constr type="rMarg" val="0"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst><dgm:ruleLst>{rules}</dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#
    );
    lay_out(
        &data(&[leaf("A")]),
        &def(&root),
        7_200_000.0,
        5_400_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            TextNeed::fitting(fit.width >= pt * 46_500.0)
        },
    )
    .unwrap()
    .shapes
}

#[test]
fn a_rule_on_a_width_that_refers_to_another_node_reaches_that_nodes_value() {
    // The width is 0.1 of the 40 mm `userW` and the text, fixed at 30 pt, needs 1395000 EMU: the
    // rule `w` of `fact` 1 searches between the 144000 held and the 1440000 `userW` itself
    // (not 1 times the 144000), five probes from the middle, and keeps the last fitting one,
    // 1/32 of the interval from the goal (measurement `readings-ruw`).
    let shapes = ruled_node(
        r#"<dgm:constr type="w" refType="userW" fact="0.1"/>"#,
        r#"<dgm:rule type="w" fact="1"/>"#,
        30,
    );
    assert_eq!(boxes(&shapes, "n")[0].2, 1_399_500);
}

#[test]
fn a_second_rule_on_a_width_reads_its_factor_of_the_value_the_constraint_refers_to() {
    // At 65 pt the text needs 3022500, more than either rule reaches: the first rule ends at
    // `userW` (1440000), and the second at 1.5 times `userW` (2160000), not 1.5 times 1440000
    // over the constraint's 0.1 (measurement `readings-fitx`, `over-w2`).
    let shapes = ruled_node(
        r#"<dgm:constr type="w" refType="userW" fact="0.1"/>"#,
        r#"<dgm:rule type="w" fact="1"/><dgm:rule type="w" fact="1.5"/>"#,
        65,
    );
    assert_eq!(boxes(&shapes, "n")[0].2, 2_160_000);
}

#[test]
fn a_rule_on_a_width_given_as_a_value_has_nowhere_to_go() {
    let shapes = ruled_node(
        r#"<dgm:constr type="w" val="4"/>"#,
        r#"<dgm:rule type="w" fact="1"/>"#,
        30,
    );
    assert_eq!(boxes(&shapes, "n")[0].2, 144_000);
}

#[test]
fn a_length_a_rule_left_at_its_goal_is_searched_again_once_the_font_has_settled() {
    // At 65 pt the text needs more than `userW`, so the width rule ends at its goal and the font
    // rule steps down to 30 pt, which needs 1395000: the width is searched again at that size
    // and ends 1/32 of the interval from the goal, 1399500, not at the goal.
    let shapes = ruled_node(
        r#"<dgm:constr type="w" refType="userW" fact="0.1"/>"#,
        r#"<dgm:rule type="w" fact="1"/><dgm:rule type="primFontSz" val="5"/>"#,
        65,
    );
    assert_eq!(boxes(&shapes, "n")[0].2, 1_399_500);
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 3000);
}

/// A node `n` 10 mm tall in a `lin` from the top with `align` as its parameters, alone or
/// inside a composite that gives it no size.
fn aligned_column(align: &str, in_composite: bool) -> Vec<Shape> {
    let flow = format!(
        r#"<dgm:layoutNode name="f"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/>{align}</dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="10"/></dgm:constrLst><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode>"#
    );
    let root = if in_composite {
        format!(r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/>{flow}</dgm:layoutNode>"#)
    } else {
        flow
    };
    run(&[leaf("A")], &root, 3_600_000.0, 3_600_000.0)
}

#[test]
fn a_flow_is_aligned_in_its_box_as_the_alignment_parameters_say() {
    let top = r#"<dgm:param type="vertAlign" val="t"/>"#;
    assert_eq!(boxes(&aligned_column(top, false), "n")[0].1, 0);
    assert_eq!(boxes(&aligned_column("", false), "n")[0].1, 1_620_000);
    let bottom = r#"<dgm:param type="vertAlign" val="b"/>"#;
    assert_eq!(boxes(&aligned_column(bottom, false), "n")[0].1, 3_240_000);
}

#[test]
fn a_flow_its_composite_gives_no_size_has_nothing_to_align_in() {
    // The flow takes the box of what it holds (built-in `hierarchy6`: the tree stands in the
    // middle although its flow is aligned to the top).
    let top = r#"<dgm:param type="vertAlign" val="t"/>"#;
    assert_eq!(boxes(&aligned_column(top, true), "n")[0].1, 1_620_000);
}

#[test]
fn layout_nodes_that_draw_nothing_hold_their_place_in_the_order_z_offsets_move_shapes_by() {
    // A composite holding two shapes each moved back one place: the composite's own node stands
    // before them, so the first moves in front of it and the second in front of the first's
    // old place, and they stay in the order they were written (built-in `bullettimeline`).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:layoutNode name="g"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="a" val="10"/><dgm:constr type="h" for="ch" forName="a" val="10"/><dgm:constr type="w" for="ch" forName="b" val="10"/><dgm:constr type="h" for="ch" forName="b" val="10"/></dgm:constrLst><dgm:layoutNode name="a" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rect" zOrderOff="-1"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="b" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="ellipse" zOrderOff="-1"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 3_600_000.0, 3_600_000.0);
    let names: Vec<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["a", "b"]);
}

/// Two items in a row, each a composite holding a circle `c` that shows the sibling transition
/// after the item, and between them a two-dimensional connector `s` that joins the circles.
fn dotted_row(ends: &str) -> Vec<Shape> {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromL"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="item" val="40"/><dgm:constr type="h" for="ch" forName="item" val="40"/><dgm:constr type="w" for="ch" forName="s" val="5"/><dgm:constr type="h" for="ch" forName="s" val="5"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="item"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="ctrX" for="ch" forName="c" refType="w" fact="0.5"/><dgm:constr type="ctrY" for="ch" forName="c" refType="h" fact="0.5"/><dgm:constr type="w" for="ch" forName="c" val="10"/><dgm:constr type="h" for="ch" forName="c" val="10"/></dgm:constrLst><dgm:forEach axis="followSib" ptType="sibTrans" hideLastTrans="0" cnt="1"><dgm:layoutNode name="c" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="ellipse"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:forEach></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1"><dgm:layoutNode name="s" styleLbl="node1"><dgm:alg type="conn"><dgm:param type="srcNode" val="c"/><dgm:param type="dstNode" val="c"/>{ends}</dgm:alg><dgm:shape type="conn"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="stemThick" val="1"/></dgm:constrLst></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#
    );
    run(&[leaf("A"), leaf("B")], &root, 7_200_000.0, 3_600_000.0)
}

#[test]
fn a_connector_without_heads_joining_named_marks_is_a_bar_between_the_marks_of_its_two_nodes() {
    // The circles are 10 mm across at the middle of 40 mm items 5 mm apart: centres 45 mm
    // apart, the bar the 35 mm between their edges and as thick as `stemThick` (1 mm). The
    // second circle is the mark of the next item, not the first one again (built-in
    // `numbereddotshorizontal`).
    let shapes = dotted_row(
        r#"<dgm:param type="begSty" val="noArr"/><dgm:param type="endSty" val="noArr"/>"#,
    );
    let bar = shapes.iter().find(|s| s.name == "s").unwrap();
    assert_eq!(bar.preset, "rect");
    assert_eq!((bar.frame.cx, bar.frame.cy), (1_260_000, 36_000));
    // It shows the point a circle shows, so it keeps that circle's text rectangle and holds the
    // default empty paragraph.
    let circle = shapes.iter().find(|s| s.name == "c").unwrap();
    assert_eq!(bar.text_frame, circle.text_frame);
    let text = bar.text.as_ref().unwrap();
    assert_eq!(text.paragraphs[0].size, 3600);
    assert_eq!(text.insets, [22_860; 4]);
}

/// Two `comp` nodes as wide as the row, each holding a column (`lin` from the top) of a space
/// and a box that draws; the row's list writes the heights of both for all descendants as
/// `space` and `box` shares of a `comp`'s height or width (`refType` `h` or `w`).
fn spaced_column(ref_type: &str, space: &str, boxed: &str) -> Vec<Shape> {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromL"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="comp" refType="w"/><dgm:constr type="h" for="ch" forName="comp" refType="h"/><dgm:constr type="h" for="des" forName="vsp" refType="{ref_type}" refFor="ch" refForName="comp" fact="{space}"/><dgm:constr type="h" for="des" forName="box" refType="{ref_type}" refFor="ch" refForName="comp" fact="{boxed}"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="comp"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="inner" refType="w"/><dgm:constr type="h" for="ch" forName="inner" refType="h"/><dgm:constr type="l" for="ch" forName="inner" val="0"/><dgm:constr type="t" for="ch" forName="inner" val="0"/></dgm:constrLst><dgm:layoutNode name="inner"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="vsp" refType="w"/><dgm:constr type="w" for="ch" forName="box" refType="w"/></dgm:constrLst><dgm:layoutNode name="vsp"><dgm:alg type="sp"/></dgm:layoutNode><dgm:layoutNode name="box" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rect"/></dgm:layoutNode></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#
    );
    run(&[leaf("A"), leaf("B")], &root, 8_128_000.0, 5_418_667.0)
}

#[test]
fn a_column_holding_a_space_and_a_box_is_centred_with_the_space() {
    // Heights 0.5 and 0.2 of the 5418667 EMU the comp stands: 2709333 and 1083733, a block of
    // 3793066 centred in the box, 812800 from the top (measurement `readings-rdes`). The box
    // draws, so the column is not a column of spaces and keeps its width.
    let shapes = spaced_column("h", "0.5", "0.2");
    let b = boxes(&shapes, "box");
    assert_eq!(b.len(), 2);
    assert_eq!(b[0], (0, 3_522_133, 4_064_000, 1_083_733));
}

#[test]
fn a_column_too_tall_with_its_space_scales_both_though_the_box_alone_fits() {
    // 0.5 and 0.2 of the comp's width, 8128000 before the row scales it: 4064000 and 1625600,
    // 5689600 together in 5418667, so the column scales both by about 0.952 and the box stands
    // 1547812 tall, 3870192 down (measurement `readings-rdes`).
    let shapes = spaced_column("w", "0.5", "0.2");
    let b = boxes(&shapes, "box");
    assert_eq!(b[0].3, 1_547_812);
    assert_eq!(b[0].1, 3_870_192);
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
    assert_eq!(s.text_turn, 0.0);
}

/// One node of a shape turned `turn` degrees whose text turns as `auto` says, as the turns
/// of its shape and of its text past it.
fn turns(turn: i32, auto: &str) -> (f64, f64) {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx">{auto}</dgm:alg><dgm:shape type="rect" rot="{turn}"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode>"#
    );
    let shapes = run(&[leaf("A")], &root, 7_200_000.0, 3_600_000.0);
    let t = shapes.iter().find(|s| s.name == "t").unwrap();
    (t.rotation.rem_euclid(360.0), t.text_turn)
}

/// The words of a node stay upright by turning back as far as their shape turned, as the
/// quadrants of the built-in `cycle4` state it (90 with -90, 180 with 180, 270 with 90).
#[test]
fn upright_text_turns_back_as_far_as_its_shape_turned() {
    for (turn, back) in [
        (0, 0.0),
        (90, 270.0),
        (180, 180.0),
        (270, 90.0),
        (30, 330.0),
    ] {
        assert_eq!(turns(turn, ""), (f64::from(turn), back));
    }
}

#[test]
fn text_that_turns_with_its_shape_states_no_turn_unless_gravity_rights_it() {
    let grav = r#"<dgm:param type="autoTxRot" val="grav"/>"#;
    let none = r#"<dgm:param type="autoTxRot" val="none"/>"#;
    for (turn, righted) in [
        (90, 0.0),
        (135, 180.0),
        (180, 180.0),
        (270, 0.0),
        (295, 0.0),
    ] {
        assert_eq!(turns(turn, grav), (f64::from(turn), righted));
        assert_eq!(turns(turn, none), (f64::from(turn), 0.0));
    }
}

/// A composite holding a shape `s` 60 by 20 mm and a text node `t` over it whose right edge
/// stands 10 mm in from the shape's (`rOff`); `inside` is the two layout nodes.
fn rounded_text(inside: &str) -> Vec<Shape> {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="l" for="ch" forName="s" val="0"/><dgm:constr type="t" for="ch" forName="s" val="0"/><dgm:constr type="w" for="ch" forName="s" val="60"/><dgm:constr type="h" for="ch" forName="s" val="20"/><dgm:constr type="l" for="ch" forName="t" refType="l" refFor="ch" refForName="s"/><dgm:constr type="r" for="ch" forName="t" refType="r" refFor="ch" refForName="s"/><dgm:constr type="rOff" for="ch" forName="t" val="-10"/><dgm:constr type="t" for="ch" forName="t" refType="t" refFor="ch" refForName="s"/><dgm:constr type="b" for="ch" forName="t" refType="b" refFor="ch" refForName="s"/></dgm:constrLst>{inside}</dgm:layoutNode>"#
    );
    run(&[leaf("A")], &root, 7_200_000.0, 3_600_000.0)
}

#[test]
fn a_text_node_narrowed_by_an_edge_offset_writes_its_text_in_its_shapes_text_inset() {
    // The text node's box is the shape's with its right edge moved in by 10 mm (`rOff`), so
    // its text rectangle is that box inset by a rounded rectangle's text inset (adjust 0.1 of
    // the 20 mm side: 0.29289 of 2 mm), not the box itself (built-in `vprocess5`).
    let shapes = rounded_text(
        r#"<dgm:layoutNode name="s" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="roundRect"><dgm:adjLst><dgm:adj idx="1" val="0.1"/></dgm:adjLst></dgm:shape><dgm:presOf axis="self"/></dgm:layoutNode><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="roundRect" hideGeom="true"><dgm:adjLst><dgm:adj idx="1" val="0.1"/></dgm:adjLst></dgm:shape><dgm:presOf axis="self"/></dgm:layoutNode>"#,
    );
    let s = shapes.iter().find(|s| s.name == "s").unwrap();
    assert_eq!(s.frame.cx, 2_160_000);
    // The box is 50 mm wide and 20 mm tall; the inset is 0.29289 * 0.1 * 720000 on each side.
    assert_eq!(s.text_frame.x, s.frame.x + 21_088);
    assert_eq!(s.text_frame.cx, 1_800_000 - 2 * 21_088);
    assert_eq!(s.text_frame.cy, 720_000 - 2 * 21_088);
}

#[test]
fn a_width_held_at_least_twice_the_height_in_a_room_too_narrow_for_it_lowers_the_height() {
    // The root's child composite is held at least twice as wide as it is tall
    // (`op="gte"` on `w` against `h` of the same child); the frame is 7.2 by 5.4 mm-units
    // (7200000 by 5400000 EMU), so the width stays and the height drops to half of it, 3600000,
    // the child standing in the middle of the frame (built-in `circularpicturecallout`).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="c" refType="w"/><dgm:constr type="h" for="ch" forName="c" refType="h"/><dgm:constr op="gte" type="w" for="ch" forName="c" refType="h" refFor="ch" refForName="c" fact="2"/></dgm:constrLst><dgm:layoutNode name="c"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="p" refType="h"/><dgm:constr type="h" for="ch" forName="p" refType="h"/><dgm:constr type="l" for="ch" forName="p" val="0"/><dgm:constr type="t" for="ch" forName="p" val="0"/></dgm:constrLst><dgm:layoutNode name="p" styleLbl="node1"><dgm:alg type="sp"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 5_400_000.0);
    let p = boxes(&shapes, "p")[0];
    assert_eq!((p.2, p.3), (3_600_000, 3_600_000));
    assert_eq!(p.1, 900_000);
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

/// Lays `root` out for `items` in a frame `w` by `h` EMU, text of `pt` points needing
/// `per_point` EMU of height a point and a word that fits no line when the size passes
/// `widest` points.
fn run_text(
    items: &[It],
    root: &str,
    frame: (f64, f64),
    per_point: f64,
    widest: f64,
) -> Vec<Shape> {
    lay_out(&data(items), &def(root), frame.0, frame.1, &mut |fit| {
        let pt = f64::from(fit.paragraphs[0].size) / 100.0;
        if pt > widest {
            return TextNeed {
                fits: false,
                height: f64::INFINITY,
            };
        }
        let height = pt * per_point;
        TextNeed {
            fits: height <= fit.height + 1e-6,
            height,
        }
    })
    .unwrap()
    .shapes
}

#[test]
fn a_text_node_that_grows_takes_the_height_a_doubling_and_five_halvings_reach() {
    // The text needs 800000 EMU at 20 pt in a node that starts 360000 tall. PowerPoint tries
    // 1, 2 and 4 times the start (the first fit), then halves the interval from 2 to 4 five
    // times: the smallest probe that fits is 2.25 times the start, 810000 (measurement
    // `readings-grow2`), not the 800000 the text needs.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="h" val="10"/><dgm:constr type="primFontSz" val="20"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run_text(
        &[leaf("A")],
        root,
        (3_600_000.0, 5_400_000.0),
        40_000.0,
        99.0,
    );
    assert_eq!(boxes(&shapes, "n")[0].3, 810_000);
}

#[test]
fn a_text_node_no_constraint_gives_a_height_starts_100_mm_tall_in_a_flow() {
    // No height for the node: it starts at 100 mm (3600000 EMU) and a text that fits there
    // leaves it so; a text needing 4000000 EMU grows it to 1.125 times that, 4050000.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="primFontSz" val="20"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let frame = (3_600_000.0, 5_400_000.0);
    let fitting = run_text(&[leaf("A")], root, frame, 100_000.0, 99.0);
    assert_eq!(boxes(&fitting, "n")[0].3, 3_600_000);
    let growing = run_text(&[leaf("A")], root, frame, 200_000.0, 99.0);
    assert_eq!(boxes(&growing, "n")[0].3, 4_050_000);
}

#[test]
fn a_node_whose_own_constraint_caps_its_height_does_not_grow_past_it() {
    // A heading the list gives 10 mm and its own constraint holds to 0.4 of its width (1440000
    // of 3600000), whose text needs 2000000: its rule would grow it to 2250000, its own bound
    // stops it at the cap. The text then fits at no size and the bound ended short of it, so
    // the column goes through the shared search twice and the heading stands (1023/1024)^2 of
    // the cap (measured in PowerPoint 16.114, `readings-fitx2` `over-capped`: 3251200 drawn
    // 3244853).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="10"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr op="lte" type="h" refType="w" fact="0.4"/><dgm:constr type="primFontSz" val="20"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run_text(
        &[leaf("A")],
        root,
        (3_600_000.0, 5_400_000.0),
        100_000.0,
        99.0,
    );
    assert_eq!(boxes(&shapes, "n")[0].3, 1_437_188);
}

#[test]
fn a_value_a_rule_moved_is_read_again_by_the_constraints_that_refer_to_it() {
    // Three boxes and the spaces between them (half a box wide): the root's rule shrinks the
    // boxes' width until the row fits, and the spaces follow the boxes they refer to, so the
    // row is 4 boxes wide, not 3 boxes and two spaces of the width the boxes started at.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="b" refType="w"/><dgm:constr type="h" for="ch" forName="b" refType="h"/><dgm:constr type="w" for="ch" forName="s" refType="w" refFor="ch" refForName="b" fact="0.5"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="w" for="ch" forName="b" val="0"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="b" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1"><dgm:layoutNode name="s"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(&three(), root, 8_000_000.0, 1_000_000.0);
    let b = boxes(&shapes, "b");
    assert_eq!(b.len(), 3);
    let (first, second) = (b[0], b[1]);
    // One box and one space (half a box) apart, the row filling the frame.
    let step = second.0 - first.0;
    assert!(
        (step as f64 - 1.5 * first.2 as f64).abs() <= 2.0,
        "{step} {}",
        first.2
    );
    assert!(
        (first.2 as f64 - 2_000_000.0).abs() < 8_000.0,
        "{}",
        first.2
    );
}

#[test]
fn a_font_rule_steps_while_a_word_fits_no_line_and_the_nodes_grow_at_that_size() {
    // A column holding a text node that grows: its text needs 40000 EMU a point, and no word
    // fits a line past 30 pt. The root's font rule steps the size down from 65 pt to 30 pt
    // although the children fit the column all the while, and the node grows at 30 pt.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="10"/><dgm:constr type="primFontSz" for="ch" forName="n" val="65"/><dgm:constr type="tMarg" for="ch" forName="n" val="0"/><dgm:constr type="bMarg" for="ch" forName="n" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" for="ch" forName="n" val="5"/></dgm:ruleLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run_text(
        &[leaf("A")],
        root,
        (3_600_000.0, 20_000_000.0),
        40_000.0,
        30.0,
    );
    // 30 pt needs 1200000: from 360000 the doubling reaches 4 times (1440000), and the
    // halvings of 2 to 4 land on 3.375 times the start, 1215000.
    assert_eq!(boxes(&shapes, "n")[0].3, 1_215_000);
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 3000);
}

#[test]
fn nodes_an_equ_constraint_ties_to_another_nodes_size_take_the_smallest_that_fits_them_all() {
    // `p2` is tied to `p1` by `equ` (built-in `circlearrowprocess`: `Parent2` to `Parent1`):
    // the long text only fits at 30 pt, the short one would fit at 50, and both take 30.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" ptType="node" refType="w" fact="0.5"/><dgm:constr type="h" for="ch" ptType="node" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="p1" val="65"/><dgm:constr op="equ" type="primFontSz" for="ch" forName="p2" refType="primFontSz" refFor="ch" refForName="p1" fact="1"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node" st="1" cnt="1"><dgm:layoutNode name="p1" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach><dgm:forEach axis="ch" ptType="node" st="2" cnt="1"><dgm:layoutNode name="p2" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[leaf("short"), leaf("a much longer text")]),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let limit = if fit.paragraphs[0].text.len() > 8 {
                30.0
            } else {
                50.0
            };
            TextNeed::fitting(pt <= limit)
        },
    )
    .unwrap()
    .shapes;
    let sizes: Vec<u32> = shapes
        .iter()
        .filter_map(|s| s.text.as_ref().map(|t| t.paragraphs[0].size))
        .collect();
    assert_eq!(sizes, vec![3000, 3000]);
}

#[test]
fn a_height_rule_between_the_height_held_and_a_factor_of_it_is_searched_in_thirty_seconds() {
    // The `h` rule of `process1` (1.5 times): the text needs 396000 EMU in a node 360000
    // tall, the interval to 540000 is halved five times, and the smallest probe that fits is
    // 7/32 of the way from the held height, 399375 (built-in `process1`: 937022 grows to
    // 980944, 3/64 of its height), not the 396000 the text needs.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="h" val="10"/><dgm:constr type="primFontSz" val="18"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="h" fact="1.5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run_text(
        &[leaf("A")],
        root,
        (3_600_000.0, 2_000_000.0),
        22_000.0,
        99.0,
    );
    assert_eq!(boxes(&shapes, "n")[0].3, 399_375);
}

#[test]
fn a_rule_on_the_primary_size_lowers_that_size_while_the_secondary_size_stays() {
    // `numbereddotshorizontal`: the descriptions take their secondary size (14 pt) and the
    // primary size from it, and the rule lowers the primary size alone: the node's own
    // paragraph steps down to what fits (11 pt) and the bullets under it keep 14 pt.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" refType="h"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="desOrSelf" ptType="node"/><dgm:constrLst><dgm:constr type="secFontSz" val="14"/><dgm:constr type="primFontSz" refType="secFontSz"/></dgm:constrLst><dgm:ruleLst><dgm:rule type="primFontSz" val="7"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[It("Lead", vec![leaf("Ann")])]),
        &def(root),
        3_600_000.0,
        3_600_000.0,
        &mut |fit| TextNeed::fitting(fit.paragraphs[0].size <= 1100),
    )
    .unwrap()
    .shapes;
    let sizes: Vec<u32> = shapes[0]
        .text
        .as_ref()
        .unwrap()
        .paragraphs
        .iter()
        .map(|p| p.size)
        .collect();
    assert_eq!(sizes, vec![1100, 1400]);
}

#[test]
fn a_rule_on_the_secondary_size_lowers_the_size_of_the_points_under_the_node() {
    // `target3`: the items' box has a rule on `secFontSz` only, so its fit moves that size
    // although no constraint of it refers to the secondary size.
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="n" val="65"/><dgm:constr type="secFontSz" for="ch" forName="n" val="65"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"><dgm:param type="stBulletLvl" val="1"/></dgm:alg><dgm:shape type="rect"/><dgm:presOf axis="des" ptType="node"/><dgm:ruleLst><dgm:rule type="secFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[It("Lead", vec![leaf("Ann")])]),
        &def(root),
        3_600_000.0,
        3_600_000.0,
        &mut |fit| TextNeed::fitting(fit.paragraphs[0].size <= 3500),
    )
    .unwrap()
    .shapes;
    assert_eq!(shapes[0].text.as_ref().unwrap().paragraphs[0].size, 3500);
}

#[test]
fn a_size_held_to_a_factor_of_another_nodes_follows_the_size_that_node_was_fitted_to() {
    // `b` is held to half of `a`'s size (`lte`): `a` fits at most 20 pt, so `b` takes 10 pt,
    // not half of the 65 pt `a` started at (built-in `process2`: arrows' text at 0.8 of the
    // nodes').
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" ptType="node" refType="w" fact="0.5"/><dgm:constr type="h" for="ch" ptType="node" refType="h"/><dgm:constr type="primFontSz" for="ch" forName="a" val="65"/><dgm:constr type="primFontSz" for="ch" forName="b" val="55"/><dgm:constr op="lte" type="primFontSz" for="ch" forName="b" refType="primFontSz" refFor="ch" refForName="a" fact="0.5"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node" st="1" cnt="1"><dgm:layoutNode name="a" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach><dgm:forEach axis="ch" ptType="node" st="2" cnt="1"><dgm:layoutNode name="b" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="primFontSz" val="5"/></dgm:ruleLst></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[leaf("one"), leaf("two")]),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |fit| {
            let pt = f64::from(fit.paragraphs[0].size) / 100.0;
            let limit = if fit.paragraphs[0].text == "one" {
                20.0
            } else {
                100.0
            };
            TextNeed::fitting(pt <= limit)
        },
    )
    .unwrap()
    .shapes;
    let sizes: Vec<u32> = shapes
        .iter()
        .filter_map(|s| s.text.as_ref().map(|t| t.paragraphs[0].size))
        .collect();
    assert_eq!(sizes, vec![2000, 1000]);
}

/// Two boxes in a column and the arrow between them, whose words sit in a `connectorText`
/// node that draws no geometry.
fn arrow_column(conn_constraints: &str) -> Vec<Shape> {
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="lin"><dgm:param type="linDir" val="fromT"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" forName="n" refType="w"/><dgm:constr type="h" for="ch" forName="n" val="20"/><dgm:constr type="h" for="ch" forName="s" val="20"/><dgm:constr type="primFontSz" for="des" ptType="node" val="14"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1"><dgm:layoutNode name="s"><dgm:alg type="conn"/><dgm:shape type="conn"/><dgm:presOf axis="self"/><dgm:constrLst>{conn_constraints}</dgm:constrLst><dgm:layoutNode name="t"><dgm:alg type="tx"/><dgm:shape type="conn" hideGeom="true"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="lMarg" val="0"/><dgm:constr type="rMarg" val="0"/><dgm:constr type="tMarg" val="0"/><dgm:constr type="bMarg" val="0"/></dgm:constrLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#
    );
    run(&[leaf("A"), leaf("B")], &root, 7_200_000.0, 9_000_000.0)
}

#[test]
fn an_arrow_a_column_turns_is_written_with_the_extent_swapped_and_its_words_on_its_shape() {
    // Slot 20 mm tall, the arrow 8 mm wide (the constraint), turned a quarter by the
    // column: written 20 wide and 8 tall with the rotation, so that turned it covers the
    // 8 by 20 mm the constraints give (built-in `process2`). The words of `t` are not a
    // shape of their own.
    let shapes = arrow_column(r#"<dgm:constr type="w" val="8"/>"#);
    let arrows: Vec<&Shape> = shapes.iter().filter(|s| s.name == "s").collect();
    assert_eq!(arrows.len(), 1);
    assert!(shapes.iter().all(|s| s.name != "t"));
    let arrow = arrows[0];
    assert_eq!(arrow.preset, "rightArrow");
    assert_eq!(arrow.rotation, 90.0);
    assert_eq!((arrow.frame.cx, arrow.frame.cy), (720_000, 288_000));
}

#[test]
fn an_arrow_has_a_stem_of_six_tenths_of_its_head_and_a_head_half_as_long_unless_told_otherwise() {
    let default = arrow_column("");
    let told = arrow_column(
        r#"<dgm:constr type="hArH" val="10"/><dgm:constr type="wArH" val="2"/><dgm:constr type="stemThick" val="5"/>"#,
    );
    let adjust = |shapes: &[Shape]| {
        shapes
            .iter()
            .find(|s| s.name == "s")
            .map(|s| s.adjust.clone())
            .unwrap()
    };
    assert_eq!(
        adjust(&default),
        vec![("adj1".to_string(), 60_000), ("adj2".to_string(), 50_000)]
    );
    assert_eq!(
        adjust(&told),
        vec![("adj1".to_string(), 50_000), ("adj2".to_string(), 20_000)]
    );
}

#[test]
fn a_curved_connector_between_two_marks_is_the_arc_of_its_diameter_through_them() {
    // Two marks 1 mm square, at the top and the right of a circle of 100 mm: the arrow runs
    // a quarter turn clockwise from the first to the second on the circle of the
    // connector's `diam`, the box the circle's with half the thickness (0.6 of the 10 mm
    // height) and the head's width added (built-in `cycle8`: the arrows of the wedges).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="l" for="ch" forName="ma" val="50"/><dgm:constr type="t" for="ch" forName="ma" val="0"/><dgm:constr type="w" for="ch" forName="ma" val="1"/><dgm:constr type="h" for="ch" forName="ma" val="1"/><dgm:constr type="l" for="ch" forName="mb" val="100"/><dgm:constr type="t" for="ch" forName="mb" val="50"/><dgm:constr type="w" for="ch" forName="mb" val="1"/><dgm:constr type="h" for="ch" forName="mb" val="1"/><dgm:constr type="l" for="ch" forName="arc" val="0"/><dgm:constr type="t" for="ch" forName="arc" val="0"/></dgm:constrLst><dgm:layoutNode name="ma"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode><dgm:layoutNode name="mb"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode><dgm:forEach axis="ch" ptType="node"><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1" hideLastTrans="false"><dgm:layoutNode name="arc" styleLbl="node1"><dgm:alg type="conn"><dgm:param type="connRout" val="curve"/><dgm:param type="srcNode" val="ma"/><dgm:param type="dstNode" val="mb"/><dgm:param type="begPts" val="tL"/><dgm:param type="endPts" val="tL"/><dgm:param type="begSty" val="noArr"/><dgm:param type="endSty" val="arr"/></dgm:alg><dgm:shape type="conn"/><dgm:presOf/><dgm:constrLst><dgm:constr type="h" val="10"/><dgm:constr type="diam" val="100"/><dgm:constr type="w" val="1"/><dgm:constr type="begPad" val="0"/><dgm:constr type="endPad" val="0"/></dgm:constrLst></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 7_200_000.0);
    let arc = shapes.iter().find(|s| s.name == "arc").expect("an arc");
    assert_eq!(arc.preset, "circularArrow");
    assert_eq!(arc.frame.cx, 4_068_000);
    let adj = |n: &str| arc.adjust.iter().find(|(k, _)| k == n).unwrap().1;
    assert_eq!(adj("adj4"), 16_200_000);
}

#[test]
fn text_nodes_an_equ_on_the_height_ties_together_stand_as_tall_as_the_tallest_grown() {
    // Two columns each hold a text node that grows from 5 mm; one text needs 80000 EMU
    // more than the other, and both nodes stand as tall as the taller (built-in `hlist1`: the
    // items' boxes of all columns).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="col" refType="w" fact="0.5"/><dgm:constr type="h" for="ch" forName="col" refType="h"/><dgm:constr op="equ" type="h" for="des" forName="t"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="composite"/><dgm:shape/><dgm:presOf/><dgm:constrLst><dgm:constr type="w" for="ch" forName="t" refType="w"/><dgm:constr type="h" for="ch" forName="t" val="5"/><dgm:constr type="primFontSz" for="ch" forName="t" val="20"/><dgm:constr type="tMarg" for="ch" forName="t" val="0"/><dgm:constr type="bMarg" for="ch" forName="t" val="0"/></dgm:constrLst><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let shapes = lay_out(
        &data(&[leaf("short"), leaf("a longer text")]),
        &def(root),
        7_200_000.0,
        5_000_000.0,
        &mut |fit| {
            let need = if fit.paragraphs[0].text.len() > 6 {
                900_000.0
            } else {
                820_000.0
            };
            TextNeed {
                fits: need <= fit.height + 1e-6,
                height: need,
            }
        },
    )
    .unwrap()
    .shapes;
    let heights: Vec<i64> = boxes(&shapes, "t").iter().map(|b| b.3).collect();
    assert_eq!(heights.len(), 2);
    assert_eq!(heights[0], heights[1], "{shapes:?}");
    assert!(heights[0] >= 900_000, "{heights:?}");
}

#[test]
fn a_long_curve_between_the_corners_of_marks_at_one_place_runs_nearly_all_the_way_round() {
    // Two marks 1 mm square at the top of a circle of 100 mm, the arrow from the first's top
    // left to the second's top right: the route kind `longCurve` runs on clockwise all but a
    // sliver of the circle (built-in `cycle8` with one wedge).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="l" for="ch" forName="ma" val="50"/><dgm:constr type="t" for="ch" forName="ma" val="0"/><dgm:constr type="w" for="ch" forName="ma" val="1"/><dgm:constr type="h" for="ch" forName="ma" val="1"/><dgm:constr type="l" for="ch" forName="mb" val="50"/><dgm:constr type="t" for="ch" forName="mb" val="0"/><dgm:constr type="w" for="ch" forName="mb" val="1"/><dgm:constr type="h" for="ch" forName="mb" val="1"/><dgm:constr type="l" for="ch" forName="arc" val="0"/><dgm:constr type="t" for="ch" forName="arc" val="0"/></dgm:constrLst><dgm:layoutNode name="ma"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode><dgm:layoutNode name="mb"><dgm:alg type="sp"/><dgm:shape/><dgm:presOf/></dgm:layoutNode><dgm:forEach axis="ch" ptType="node"><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1" hideLastTrans="false"><dgm:layoutNode name="arc" styleLbl="node1"><dgm:alg type="conn"><dgm:param type="connRout" val="longCurve"/><dgm:param type="srcNode" val="ma"/><dgm:param type="dstNode" val="mb"/><dgm:param type="begPts" val="tL"/><dgm:param type="endPts" val="tR"/><dgm:param type="begSty" val="arr"/><dgm:param type="endSty" val="noArr"/></dgm:alg><dgm:shape type="conn"/><dgm:presOf/><dgm:constrLst><dgm:constr type="h" val="10"/><dgm:constr type="diam" val="100"/><dgm:constr type="w" val="1"/><dgm:constr type="begPad" val="0"/><dgm:constr type="endPad" val="0"/></dgm:constrLst></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 7_200_000.0);
    let arc = shapes.iter().find(|s| s.name == "arc").expect("an arc");
    assert_eq!(arc.preset, "circularArrow");
    assert_eq!(arc.frame.cx, 4_068_000);
    let adj = |n: &str| arc.adjust.iter().find(|(k, _)| k == n).unwrap().1;
    // From the first mark's corner right round to a point just before it.
    let start = adj("adj4");
    assert!((start - 16_200_000).abs() < 100_000, "{start}");
}

#[test]
fn a_connector_on_the_document_point_joins_the_marks_it_names_on_the_ring_through_them() {
    // Three marks on a quarter of a ring (`stAng` 45, `spanAng` 90) and a headless curve
    // between the first and the last by their centres: a `blockArc` on the circle the marks
    // stand on, from the angle of one to the angle of the other, a quarter turn apart
    // (built-in `verticalcurvedlist`: the arc beside the list).
    let mark = |n: &str| {
        format!(
            r#"<dgm:layoutNode name="{n}"><dgm:alg type="sp"/><dgm:shape type="rect" hideGeom="true"/><dgm:presOf/></dgm:layoutNode>"#
        )
    };
    let root = format!(
        r#"<dgm:layoutNode name="d"><dgm:alg type="cycle"><dgm:param type="stAng" val="45"/><dgm:param type="spanAng" val="90"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" ptType="all" forName="a" val="1"/><dgm:constr type="h" for="ch" forName="a" val="1"/><dgm:constr type="w" for="ch" forName="b" val="1"/><dgm:constr type="h" for="ch" forName="b" val="1"/><dgm:constr type="w" for="ch" forName="c" val="1"/><dgm:constr type="h" for="ch" forName="c" val="1"/><dgm:constr type="w" for="ch" forName="arc" val="1"/><dgm:constr type="h" for="ch" forName="arc" val="1"/></dgm:constrLst>{a}<dgm:layoutNode name="arc" styleLbl="node1"><dgm:alg type="conn"><dgm:param type="connRout" val="curve"/><dgm:param type="srcNode" val="a"/><dgm:param type="dstNode" val="c"/><dgm:param type="begPts" val="ctr"/><dgm:param type="endPts" val="ctr"/><dgm:param type="endSty" val="noArr"/></dgm:alg><dgm:shape type="conn"/><dgm:presOf/></dgm:layoutNode>{b}{c}</dgm:layoutNode>"#,
        a = mark("a"),
        b = mark("b"),
        c = mark("c")
    );
    let shapes = run(&[leaf("A")], &root, 7_200_000.0, 7_200_000.0);
    let arc = shapes.iter().find(|s| s.name == "arc").expect("an arc");
    assert_eq!(arc.preset, "blockArc");
    let adj = |n: &str| arc.adjust.iter().find(|(k, _)| k == n).unwrap().1;
    let sweep = (adj("adj2") - adj("adj1")).rem_euclid(21_600_000);
    assert!((sweep - 5_400_000).abs() <= 2, "{sweep}");
}

#[test]
fn a_bent_connector_in_a_snake_leaves_by_the_side_that_faces_the_next_node_and_its_words_sit_in_its_middle()
 {
    // Four nodes, two to a row, joined by bent lines: the line between two nodes of a row
    // runs from the right side of the first to the left side of the second, the one between
    // rows from the bottom of the second node to the top of the third (the next in the row
    // below, to its left). `begPad` -0.05 mm starts a line 1800 EMU inside the node it leaves
    // and `endPad` 0.9 mm stops it 32400 EMU before the node it reaches; the words of the
    // line are `connDist` times 0.05 wide and are not a shape of their own; the line is
    // drawn behind the node before it (built-in `bprocess3`).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="snake"><dgm:param type="grDir" val="tL"/><dgm:param type="flowDir" val="row"/><dgm:param type="contDir" val="sameDir"/><dgm:param type="bkpt" val="endCnv"/></dgm:alg><dgm:constrLst><dgm:constr type="w" for="ch" ptType="node" refType="w"/><dgm:constr type="w" for="ch" ptType="sibTrans" refType="w" refFor="ch" refPtType="node" fact="0.23"/><dgm:constr op="equ" type="sp" refType="w" refFor="ch" refForName="s"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="n" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="h" refType="w" fact="0.6"/></dgm:constrLst></dgm:layoutNode><dgm:forEach axis="followSib" ptType="sibTrans" cnt="1"><dgm:layoutNode name="s"><dgm:alg type="conn"><dgm:param type="connRout" val="bend"/><dgm:param type="dim" val="1D"/><dgm:param type="begPts" val="midR bCtr"/><dgm:param type="endPts" val="midL tCtr"/></dgm:alg><dgm:shape type="conn" zOrderOff="-2"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="begPad" val="-0.05"/><dgm:constr type="endPad" val="0.9"/><dgm:constr type="userA" for="ch" refType="connDist"/></dgm:constrLst><dgm:layoutNode name="t"><dgm:alg type="tx"/><dgm:shape type="rect" hideGeom="true"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr type="userA"/><dgm:constr type="w" refType="userA" fact="0.05"/><dgm:constr type="h" val="1"/></dgm:constrLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:forEach></dgm:layoutNode>"#;
    let items = [leaf("A"), leaf("B"), leaf("C"), leaf("D")];
    let shapes = run(&items, root, 8_128_000.0, 5_418_667.0);
    let names: Vec<&str> = shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["s", "n", "s", "n", "s", "n", "n"]);
    let (nodes, lines) = (boxes(&shapes, "n"), boxes(&shapes, "s"));
    let near = |x: i64, y: i64| assert!((x - y).abs() <= 1, "{x} {y}");
    // Between two nodes of the first row.
    let (a, b) = (nodes[0], nodes[1]);
    near(lines[0].0, a.0 + a.2 - 1800);
    near(lines[0].2, b.0 - (a.0 + a.2) + 1800 - 32400);
    // Between the rows: from the bottom of the second node down to the top of the third.
    let (second, third) = (nodes[1], nodes[2]);
    let sibling = shapes.iter().filter(|s| s.name == "s").nth(1).unwrap();
    near(sibling.frame.y, second.1 + second.3 - 1800);
    near(sibling.frame.x, third.0 + third.2 / 2);
    assert!(sibling.path.as_ref().is_some_and(|p| p.len() == 4));
    // The words: a text frame 0.05 of the distance between the line's points wide, in the
    // middle of the line.
    let first = shapes.iter().find(|s| s.name == "s").unwrap();
    near(first.text_frame.cx, (b.0 - (a.0 + a.2)) * 5 / 100);
    near(
        first.text_frame.x + first.text_frame.cx / 2,
        first.frame.x + first.frame.cx / 2,
    );
}

#[test]
fn a_bound_against_another_nodes_height_reads_the_height_its_list_gave_it() {
    // `p` is 20 mm tall by its list and held by its own constraint to 0.05 of its 7.2 million
    // EMU wide box, 360000; the shape behind it is held to 1.5 times the height the list gave
    // `p`, 1080000, not to 1.5 times the 360000 its own bound leaves it (built-in `process3`).
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="composite"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="p" refType="w"/><dgm:constr type="h" for="ch" forName="p" val="20"/><dgm:constr type="w" for="ch" forName="q" refType="w"/><dgm:constr op="lte" type="h" for="ch" forName="q" refType="h" refFor="ch" refForName="p" fact="1.5"/><dgm:constr op="gte" type="h" for="ch" forName="q" refType="h" refFor="ch" refForName="p" fact="1.5"/></dgm:constrLst><dgm:layoutNode name="p" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:constrLst><dgm:constr op="lte" type="h" refType="w" fact="0.05"/></dgm:constrLst></dgm:layoutNode><dgm:layoutNode name="q"><dgm:alg type="sp"/><dgm:shape type="rect"/><dgm:presOf/></dgm:layoutNode></dgm:layoutNode>"#;
    let shapes = run(&[leaf("A")], root, 7_200_000.0, 3_600_000.0);
    assert_eq!(boxes(&shapes, "p")[0].3, 360_000);
    assert_eq!(boxes(&shapes, "q")[0].3, 1_080_000);
}

/// The work a layout of `count` columns, each holding a text node tied to the others on its
/// height, spends.
fn tied_work(count: usize) -> usize {
    let root = r#"<dgm:layoutNode name="d"><dgm:alg type="lin"/><dgm:constrLst><dgm:constr type="w" for="ch" forName="col" refType="w" fact="0.001"/><dgm:constr type="h" for="ch" forName="col" refType="h"/><dgm:constr op="equ" type="h" for="des" forName="t"/></dgm:constrLst><dgm:forEach axis="ch" ptType="node"><dgm:layoutNode name="col"><dgm:alg type="composite"/><dgm:shape/><dgm:presOf/><dgm:constrLst><dgm:constr type="w" for="ch" forName="t" refType="w"/><dgm:constr type="h" for="ch" forName="t" val="5"/></dgm:constrLst><dgm:layoutNode name="t" styleLbl="node1"><dgm:alg type="tx"/><dgm:shape type="rect"/><dgm:presOf axis="self"/><dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst></dgm:layoutNode></dgm:layoutNode></dgm:forEach></dgm:layoutNode>"#;
    let items: Vec<It> = (0..count).map(|_| leaf("a")).collect();
    lay_out(
        &data(&items),
        &def(root),
        7_200_000.0,
        3_600_000.0,
        &mut |fit| TextNeed {
            fits: 900_000.0 <= fit.height + 1e-6,
            height: 900_000.0,
        },
    )
    .unwrap()
    .work
}

#[test]
fn tied_text_heights_cost_work_in_step_with_the_nodes_tied_not_their_square() {
    // The tallest of a group is found once, so five times the nodes cost about five times
    // the work, not twenty-five times.
    let (small, large) = (tied_work(40), tied_work(200));
    assert!(large < small * 8, "{small} {large}");
}
