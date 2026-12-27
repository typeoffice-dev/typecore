//! What the effects of a shape do to the words over its face.
//!
//! The rules are PowerPoint 16.114's, `testing/powerpoint-probes/effects-and-words`.

use super::*;
use crate::effects::spec::InnerShadow;

/// The words: one box a third as wide as the face.
fn words() -> Item {
    Item::Path(PathItem::filled(
        Path::rect(Rect::new(100.0, 80.0, 100.0, 40.0)).expect("a box"),
        Fill {
            paint: Paint::Solid(rgb("000000")),
            rule: FillRule::NonZero,
        },
    ))
}

/// What `spec` draws over and under `face` with the words over it.
fn worded(spec: EffectsSpec, face: Vec<Item>) -> Vec<Item> {
    let effects = ElementEffects {
        own: Some(spec),
        ..ElementEffects::default()
    };
    let body = Body {
        face: face.len(),
        items: [face, vec![words()]].concat(),
    };
    let mut out = DisplayList::new(960.0, 540.0).expect("a list");
    let frame = frame(300.0, 200.0, 0.0);
    let extent = Extent::from(&frame);
    effects
        .apply(body, &extent, None, &mut out, &mut Notes::new(), None)
        .expect("drawn")
}

/// The effects of a list that are its face's alone.
fn face_alone() -> Vec<(&'static str, EffectList)> {
    let of = EffectList::default;
    vec![
        (
            "a glow",
            EffectList {
                glow: Some((10.0, rgb("00FF00"))),
                ..of()
            },
        ),
        (
            "soft edges",
            EffectList {
                soft_edge: Some(5.0),
                ..of()
            },
        ),
        (
            "a blur",
            EffectList {
                blur: Some((5.0, true)),
                ..of()
            },
        ),
        (
            "an inner shadow",
            EffectList {
                inner_shadow: Some(InnerShadow {
                    blur: 5.0,
                    distance: 3.0,
                    direction: 0.0,
                    color: rgb("000000"),
                }),
                ..of()
            },
        ),
        (
            "an overlay",
            EffectList {
                fill_overlay: Some(FillOverlay {
                    blend: Blend::Over,
                    fill: FillSpec::Solid(rgb("FF0000")),
                }),
                ..of()
            },
        ),
    ]
}

/// Holds `items` to the face under `effects` with the plain words over it: a filter over the face, and
/// the face itself over what lies under it.
fn assert_words_over_the_face(name: &str, items: &[Item], effects: &EffectList) {
    let [Item::Group(lit), face @ .., over] = items else {
        panic!("{name}: {} items", items.len());
    };
    assert!(lit.filter.is_some(), "{name}");
    assert_eq!(lit.items, body(), "{name}");
    let plain = if effects.lies_under() {
        body()
    } else {
        Vec::new()
    };
    assert_eq!(face, plain, "{name}");
    assert_eq!(over, &words(), "{name}");
}

#[test]
fn an_effect_of_the_face_leaves_the_words_as_they_are() {
    for (name, effects) in face_alone() {
        let items = worded(list(effects.clone()), body());
        assert_words_over_the_face(name, &items, &effects);
        // Words with neither a fill nor a line under them are all that is drawn.
        assert_eq!(worded(list(effects), Vec::new()), [words()], "{name}");
    }
}

/// What the copy lowest in `items` is of.
fn copied(items: &[Item]) -> &[Item] {
    let Some(Item::Group(copy)) = items.first() else {
        panic!("a copy");
    };
    let Some(Item::Group(inner)) = copy.items.first() else {
        panic!("what is copied");
    };
    &inner.items
}

#[test]
fn a_shadow_is_cast_from_the_face_with_its_effects_and_from_the_plain_words() {
    for (name, effects) in face_alone() {
        let shadowed = EffectList {
            outer_shadow: Some(shadow(true, "b")),
            ..effects
        };
        let items = worded(list(shadowed.clone()), body());
        assert_words_over_the_face(name, copied(&items), &shadowed);
        // The words cast it where they are all that is drawn.
        let alone = worded(list(shadowed), Vec::new());
        assert_eq!(copied(&alone), [words()], "{name}");
    }
}

#[test]
fn a_scaled_shadow_is_cast_from_the_face_alone() {
    let low = || {
        list(EffectList {
            outer_shadow: Some(OuterShadow {
                scale: (1.0, 0.5),
                ..shadow(true, "b")
            }),
            ..EffectList::default()
        })
    };
    assert_eq!(copied(&worded(low(), body())), body());
    assert_eq!(worded(low(), Vec::new()), [words()]);
}

#[test]
fn a_container_of_effects_is_drawn_over_the_words_too() {
    let items = worded(dag(true, vec![DagEffect::Blur(5.0)]), body());
    let [Item::Group(whole)] = items.as_slice() else {
        panic!("{} items", items.len());
    };
    assert!(whole.filter.is_some());
    assert_eq!(whole.items, [body(), vec![words()]].concat());
}
