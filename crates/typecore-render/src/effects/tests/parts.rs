//! Effects of an element whose parts are drawn in groups of their own.

use typecore_draw::NodeKey;

use super::*;
use crate::effects::spec::InnerShadow;

/// Two parts of the element keyed `box`.
fn two_parts() -> Vec<Item> {
    ["box#p0", "box#p1"]
        .map(|key| {
            let mut group = Group::new(body());
            group.key = Some(NodeKey::new(key).expect("a key"));
            Item::Group(group)
        })
        .into()
}

/// What `own` and an enclosing group's effects draw over the parts, drawn as a build takes them.
fn drawn_apart(own: EffectList, group: Option<EffectList>) -> Vec<Item> {
    drawn_with(true, own, group)
}

/// What `own` and an enclosing group's effects draw over the parts; `parts` as [`ElementEffects::parts`].
fn drawn_with(parts: bool, own: EffectList, group: Option<EffectList>) -> Vec<Item> {
    let effects = ElementEffects {
        own: Some(list(own)),
        group: group.map(list),
        parts,
        background: None,
        gathered: false,
    };
    let mut out = DisplayList::new(960.0, 540.0).expect("a list");
    let mut notes = Notes::new();
    let f = frame(300.0, 200.0, 0.0);
    effects
        .apply(
            Body::faced(two_parts()),
            &Extent::from(&f),
            None,
            &mut out,
            &mut notes,
            None,
        )
        .expect("drawn")
}

/// The keys in `items`, in drawing order.
fn keys(items: &[Item]) -> Vec<&str> {
    let mut out = Vec::new();
    for item in items {
        if let Item::Group(group) = item {
            out.extend(group.key.as_ref().map(NodeKey::as_str));
            out.extend(keys(&group.items));
        }
    }
    out
}

fn glow() -> EffectList {
    EffectList {
        glow: Some((10.0, rgb("00FF00"))),
        ..EffectList::default()
    }
}

fn outer() -> EffectList {
    EffectList {
        outer_shadow: Some(shadow(true, "b")),
        ..EffectList::default()
    }
}

#[test]
fn what_lies_under_an_element_is_cast_from_the_whole_of_it_apart_from_its_parts() {
    let under = [
        ("outer shadow", outer()),
        ("glow", glow()),
        (
            "glow and shadow",
            EffectList {
                outer_shadow: Some(shadow(true, "b")),
                ..glow()
            },
        ),
        ("sheared preset shadow", preset(3)),
        ("doubled preset shadow", preset(17)),
    ];
    for (name, effects) in under {
        let count = [effects.glow.is_some(), effects.outer_shadow.is_some()];
        let presets = effects
            .preset_shadow
            .as_ref()
            .map_or(0, |p| if p.preset == 17 { 2 } else { 1 });
        let count = presets + count.into_iter().filter(|stated| *stated).count();
        let items = drawn_apart(effects, None);
        let (cast, own) = items.split_at(items.len() - 2);
        assert_eq!(keys(own), ["box#p0", "box#p1"], "{name}");
        assert_eq!(keys(cast), Vec::<&str>::new(), "{name}");
        assert_eq!(cast.len(), count, "{name}");
        for item in cast {
            let Item::Group(cast) = item else {
                panic!("{name}: no group");
            };
            // What it draws is the shadow or the glow without the element.
            let filter = cast.filter.as_ref().expect("a filter");
            let last = filter.primitives().last().expect("a primitive");
            assert!(
                !matches!(last, Primitive::Merge { inputs } if inputs.contains(&Input::SourceGraphic)),
                "{name}: {last:?}"
            );
        }
    }
}

#[test]
fn an_element_and_its_cast_are_the_same_groups_whether_or_not_its_parts_are() {
    let lists = [
        glow(),
        outer(),
        EffectList {
            outer_shadow: Some(shadow(true, "b")),
            ..glow()
        },
        EffectList {
            soft_edge: Some(5.0),
            ..glow()
        },
    ];
    for effects in lists {
        let drawn = |parts| unkeyed(&drawn_with(parts, effects.clone(), Some(glow())));
        assert_eq!(drawn(false), drawn(true), "{effects:?}");
    }
}

#[test]
fn an_effect_that_changes_the_element_keeps_its_parts_in_it() {
    let soft = EffectList {
        soft_edge: Some(5.0),
        ..EffectList::default()
    };
    let inner = EffectList {
        inner_shadow: Some(InnerShadow {
            blur: 5.0,
            distance: 3.0,
            direction: 0.0,
            color: rgb("000000"),
        }),
        ..glow()
    };
    for effects in [soft, inner] {
        let items = drawn_apart(effects, None);
        assert_eq!(items.len(), 1);
        assert_eq!(keys(&items), ["box#p0", "box#p1"]);
    }
}

#[test]
fn an_element_under_its_groups_effects_and_its_own_is_drawn_for_each() {
    let items = drawn_apart(outer(), Some(glow()));
    assert_eq!(keys(&items), ["box#p0", "box#p1", "box#p0", "box#p1"]);
}

/// A face of two items under two parts, its words, with `own` over them and the face in a group keyed
/// `box#bg`.
fn faced(own: Option<EffectList>) -> Vec<Item> {
    let effects = ElementEffects {
        own: own.map(list),
        group: None,
        parts: true,
        background: Some(NodeKey::new("box#bg").expect("a key")),
        gathered: false,
    };
    let mut out = DisplayList::new(960.0, 540.0).expect("a list");
    let mut notes = Notes::new();
    let face = [body(), body()].concat();
    let body = Body {
        face: face.len(),
        items: [face, two_parts()].concat(),
    };
    effects
        .apply(
            body,
            &Extent::from(&frame(300.0, 200.0, 0.0)),
            None,
            &mut out,
            &mut notes,
            None,
        )
        .expect("drawn")
}

/// The items of the group of `items` keyed `box#bg`.
fn background(items: &[Item]) -> &[Item] {
    let Some(Item::Group(group)) = items.first() else {
        panic!("no group");
    };
    assert_eq!(group.key.as_ref().map(NodeKey::as_str), Some("box#bg"));
    &group.items
}

#[test]
fn a_face_drawn_apart_is_one_group_with_what_lies_under_the_element() {
    let face = 2 * body().len();
    let plain = faced(None);
    assert_eq!(keys(&plain), ["box#bg", "box#p0", "box#p1"]);
    assert_eq!(background(&plain).len(), face);
    for (effects, casts) in [(outer(), 1), (glow(), 1), (preset(17), 2)] {
        let items = faced(Some(effects));
        assert_eq!(keys(&items), ["box#bg", "box#p0", "box#p1"]);
        assert_eq!(items.len(), 3);
        // What they cast comes first, under the face.
        let held = background(&items);
        assert_eq!(held.len(), face + casts);
        let is_cast = |item: &Item| matches!(item, Item::Group(cast) if cast.filter.is_some());
        assert!(held[..casts].iter().all(is_cast));
    }
}

#[test]
fn a_filter_over_the_face_is_drawn_apart_from_the_words() {
    let soft = EffectList {
        soft_edge: Some(5.0),
        ..EffectList::default()
    };
    let items = faced(Some(soft));
    assert_eq!(keys(&items), ["box#bg", "box#p0", "box#p1"]);
    let [Item::Group(filtered)] = background(&items) else {
        panic!("the filtered face alone");
    };
    assert!(filtered.filter.is_some());
    assert_eq!(filtered.items.len(), 2 * body().len());
}

#[test]
fn an_element_without_a_face_has_a_background_of_what_its_words_cast() {
    let words = |own: Option<EffectList>| {
        let effects = ElementEffects {
            own: own.map(list),
            group: None,
            parts: true,
            background: Some(NodeKey::new("box#bg").expect("a key")),
            gathered: false,
        };
        let mut out = DisplayList::new(960.0, 540.0).expect("a list");
        let body = Body {
            face: 0,
            items: two_parts(),
        };
        let f = frame(300.0, 200.0, 0.0);
        effects
            .apply(
                body,
                &Extent::from(&f),
                None,
                &mut out,
                &mut Notes::new(),
                None,
            )
            .expect("drawn")
    };
    assert_eq!(keys(&words(None)), ["box#p0", "box#p1"]);
    let shadowed = words(Some(outer()));
    assert_eq!(keys(&shadowed), ["box#bg", "box#p0", "box#p1"]);
    assert_eq!(background(&shadowed).len(), 1);
}
