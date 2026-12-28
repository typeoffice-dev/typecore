//! That a layout past its bounds ends: what it costs and holds from there on is a small part of
//! the bound, however much its definition would still have it do.

use super::super::bounds_tests::{definition, fan, node};
use super::super::model::Model;
use super::super::tree::build;
use super::{Engine, MAX_HELD, MAX_WORK};
use crate::smartart::{TextFit, TextNeed};

/// `levels` flows, each in the one before and as tall as what it holds, around `inside`.
fn nested(levels: usize, inside: &str) -> String {
    (0..levels).fold(inside.to_string(), |held, _| {
        let open = r#"<dgm:ruleLst><dgm:rule type="h" val="INF"/></dgm:ruleLst>"#;
        node("f", &format!(r#"<dgm:alg type="lin"/>{open}{held}"#))
    })
}

#[test]
fn a_layout_past_its_work_takes_no_further_step() {
    // Each flow is laid out twice by the one around it, so sixty of them would take more steps
    // than could ever be made.
    let leaf = node("s", r#"<dgm:alg type="sp"/><dgm:shape type="rect"/>"#);
    let def = definition(&nested(60, &leaf), "");
    let data = fan(0);
    let model = Model::new(&data).unwrap();
    let tree = build(&model, &def).unwrap();
    let mut fits = |_: &TextFit<'_>| TextNeed::fitting(true);
    let mut e = Engine::new(&tree, &model, &mut fits);
    let left = 50_000;
    e.cost.set(MAX_WORK - left);
    e.lay_out(0, 1e6, 1e6);
    assert!(e.given_up());
    assert!(
        e.cost.get() - MAX_WORK < left,
        "{}",
        e.cost.get() - MAX_WORK
    );
}

#[test]
fn what_the_nodes_hold_is_bounded() {
    let types = ["w", "h", "l", "t", "sp", "sibSp", "begPad", "endPad"];
    let list: String = ["none", "gte", "lte"]
        .iter()
        .flat_map(|op| {
            types.map(|t| format!(r#"<dgm:constr type="{t}" for="ch" op="{op}" val="1"/>"#))
        })
        .collect();
    let def = definition(
        &format!("<dgm:constrLst>{list}</dgm:constrLst>"),
        &node("n", r#"<dgm:alg type="sp"/><dgm:shape type="rect"/>"#),
    );
    let data = fan(200);
    let model = Model::new(&data).unwrap();
    let tree = build(&model, &def).unwrap();
    let mut fits = |_: &TextFit<'_>| TextNeed::fitting(true);
    let mut e = Engine::new(&tree, &model, &mut fits);
    let start = e.held.get();
    e.lay_out(0, 1e6, 1e6);
    assert!(!e.given_up());
    let taken = e.held.get() - start;
    // A second layout of the same nodes sets the same values and is not counted again.
    e.lay_out(0, 1e6, 1e6);
    assert_eq!(e.held.get() - start, taken);

    let mut e = Engine::new(&tree, &model, &mut fits);
    e.held.set(MAX_HELD - taken / 2);
    e.lay_out(0, 1e6, 1e6);
    assert!(e.given_up());
    assert!(e.held.get() - MAX_HELD < taken);
}
