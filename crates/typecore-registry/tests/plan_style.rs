//! A plan node's style kept as its props: the style it makes is the one the props apply to,
//! a refused value is answered and not held, and a plan can move to another thread.

use typecore_layout::taffy::{Display, Style};
use typecore_registry::layout::{PartPlan, PlanStyle, apply};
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
