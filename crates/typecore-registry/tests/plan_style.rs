//! A plan node's style kept as its props: the style it makes is the one the props apply to,
//! a refused value is answered and not held, and a plan can move to another thread.

use typecore_layout::taffy::{Display, Style};
use typecore_registry::layout::{CONTAINER_PROPS, ITEM_PROPS, PartPlan, PlanStyle, apply};
use typecore_registry::node::Prop;

fn props() -> Vec<(&'static str, Prop)> {
    vec![
        ("display", Prop::String("grid".into())),
        ("gridTemplateColumns", Prop::String("[left] 1fr 2fr".into())),
        ("padding", Prop::String("1cm 2cm".into())),
        ("width", Prop::Number(720_000.0)),
        ("gap", Prop::String("5mm".into())),
    ]
}

#[test]
fn the_style_made_is_the_one_the_props_apply_to() {
    let mut held = PlanStyle::default();
    let mut applied = Style::default();
    for (name, value) in props() {
        apply(&mut applied, name, &value).unwrap();
        held.set(name, value).unwrap();
    }
    assert_eq!(held.style(), applied);
    assert_eq!(held.style().display, Display::Grid);
    assert_eq!(held.props().len(), 5);
}

#[test]
fn a_refused_value_is_answered_and_not_held() {
    let mut held = PlanStyle::default();
    held.set("display", Prop::String("flex".into())).unwrap();
    assert!(held.set("display", Prop::String("none".into())).is_err());
    assert!(held.set("width", Prop::Bool(true)).is_err());
    assert_eq!(held.props().len(), 1);
    assert_eq!(held.style().display, Display::Flex);
}

#[test]
fn a_plan_moves_to_another_thread() {
    fn sent<T: Send + Sync>() {}
    sent::<PlanStyle>();
    sent::<PartPlan>();
}

/// A value each layout prop takes; `anchor` names an element and is no style field.
fn sample(name: &str) -> Prop {
    let text = |v: &str| Prop::String(v.to_owned());
    match name {
        "display" => text("flex"),
        "flexDirection" => text("column"),
        "flexWrap" => text("wrap"),
        "flexLineCount" => Prop::Number(2.0),
        "alignItems" | "justifyItems" | "alignSelf" | "justifySelf" => text("center"),
        "alignContent" | "justifyContent" => text("space-between"),
        "gap" => text("-2mm 3mm"),
        "padding" | "margin" | "inset" => text("1cm 2cm"),
        "gridTemplateColumns" | "gridTemplateRows" => text("[a] 1fr 2fr"),
        "gridTemplateAreas" => text("\"a b\" \"c d\""),
        "gridAutoColumns" | "gridAutoRows" => text("1fr"),
        "gridAutoFlow" => text("row dense"),
        "direction" => text("rtl"),
        "contain" => text("layout"),
        "position" => text("absolute"),
        "width" | "height" | "flexBasis" => text("5cm"),
        "minWidth" | "minHeight" | "maxWidth" | "maxHeight" => text("1cm"),
        "aspectRatio" => text("16 / 9"),
        "boxSizing" => text("content-box"),
        "flexGrow" | "flexShrink" => Prop::Number(2.0),
        "gridRow" | "gridColumn" => text("1 / span 2"),
        "float" => text("left"),
        "clear" => text("both"),
        other => panic!("no sample for {other}"),
    }
}

/// Every prop a container or an item takes is held and makes the style it applies to, alone
/// and after all the others: what `apply` sets reads nothing of the style but the value.
#[test]
fn every_layout_prop_is_held_and_made_again() {
    let names: Vec<&str> = CONTAINER_PROPS
        .iter()
        .chain(ITEM_PROPS)
        .copied()
        .filter(|n| *n != "anchor")
        .collect();
    let mut all = PlanStyle::default();
    let mut applied = Style::default();
    for name in &names {
        let mut alone = PlanStyle::default();
        alone.set(name, sample(name)).unwrap();
        let mut one = Style::default();
        apply(&mut one, name, &sample(name)).unwrap();
        assert_eq!(alone.style(), one, "{name}");
        all.set(name, sample(name)).unwrap();
        apply(&mut applied, name, &sample(name)).unwrap();
    }
    assert_eq!(all.style(), applied);
    assert_eq!(all.props().len(), names.len());
}
