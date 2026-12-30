//! What is drawn of a shape in its dress.

use typecore_draw::{FillRule, GradientStop, Item, Paint, PathEl, PathItem};

use super::{Figure, Shape};
use crate::chart::dress::tests::{HATCH, RED, dressed, rgb};
use crate::chart::rig::{groups, near, paths};
use crate::chart::scale::Rect;

const HALF_RED: &str =
    r#"<a:solidFill><a:srgbClr val="C00000"><a:alpha val="50000"/></a:srgbClr></a:solidFill>"#;
const RAMP: &str = r#"<a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="616161"/></a:gs><a:gs pos="100000"><a:srgbClr val="C5C5C5"/></a:gs></a:gsLst><a:lin ang="5400000" scaled="0"/></a:gradFill>"#;
const SHADOW: &str = r#"<a:outerShdw blurRad="0" dist="0" dir="0" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"/></a:outerShdw>"#;
const GLOW: &str = r#"<a:glow rad="63500"><a:srgbClr val="FFC000"/></a:glow>"#;

/// The paths of `items` that are filled.
fn filled(items: &[Item]) -> Vec<&PathItem> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Path(path) if path.fill.is_some() => vec![path],
            Item::Group(group) => filled(&group.items),
            _ => Vec::new(),
        })
        .collect()
}

const BAR: Rect = Rect {
    x: 10.0,
    y: 20.0,
    w: 40.0,
    h: 100.0,
};

/// The key and the bar [`BAR`] of a series that states `look`.
fn bar(style: u32, look: &str) -> (Vec<Item>, Vec<Item>) {
    dressed(
        style,
        &format!("<c:spPr>{look}</c:spPr>"),
        |chart, dresses| {
            let dress = dresses.whole();
            let key = chart.alone(dress, Figure::Rect(BAR)).expect("a key");
            let bar = chart.dressed(dress, Shape::from(Figure::Rect(BAR)));
            let bar = bar.expect("a bar");
            (key, [bar.body, bar.border].concat())
        },
    )
}

/// The gradient of a bar runs along the curve of every other shape: 616161 to C5C5C5 is AAAAAA half way and
/// 737373 at a tenth.
#[test]
fn a_bars_gradient_runs_along_powerpoints_curve() {
    let (key, bar) = bar(2, RAMP);
    for items in [key, bar] {
        let [path] = filled(&items)[..] else {
            panic!("one shape");
        };
        let Some(Paint::Linear(run)) = path.fill.as_ref().map(|fill| &fill.paint) else {
            panic!("a gradient");
        };
        let stops = run.stops.as_slice();
        let at = |offset: f64| {
            let after = stops.iter().position(|stop| stop.offset >= offset);
            let after = after.expect("a stop").max(1);
            let (a, b) = (&stops[after - 1], &stops[after]);
            let share = (offset - a.offset) / (b.offset - a.offset);
            let level = |stop: &GradientStop| f64::from(stop.color.rgb.r);
            level(a) + (level(b) - level(a)) * share
        };
        assert!(near(at(0.5), f64::from(0xAA_u8), 1.5), "{}", at(0.5));
        assert!(near(at(0.1), f64::from(0x73_u8), 1.5), "{}", at(0.1));
    }
}

/// What the shadow of [`BAR`] draws of a series that states `look`.
fn shadow(look: &str) -> Vec<Item> {
    dressed(2, &format!("<c:spPr>{look}</c:spPr>"), |chart, dresses| {
        let shadow = chart.shadow(dresses.whole(), &Figure::Rect(BAR));
        shadow.expect("a shadow")
    })
}

/// A shadow that flattens and leans is a transformed copy of the bar, as PowerPoint 16.113.2 drew it.
#[test]
fn a_bars_scaled_or_skewed_shadow_is_a_copy_of_the_bar() {
    let leaning = r#"<a:effectLst><a:outerShdw blurRad="76200" sy="50000" kx="-1200000" algn="bl" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#;
    assert_eq!(groups(&shadow(leaning)).leaning, 1);
}

/// A shadow is that of the shape with its border, as opaque as each is, whatever the shape is filled with.
#[test]
fn a_shadow_is_the_silhouette_of_the_shape_with_its_border() {
    let line = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#;
    for (fill, alpha) in [(HALF_RED, 0.5), (RED, 1.0), (RAMP, 1.0), (HATCH, 1.0)] {
        let drawn = shadow(&format!("{fill}{line}<a:effectLst>{SHADOW}</a:effectLst>"));
        let drawn = paths(&drawn);
        let [cast] = &drawn[..] else {
            panic!("one silhouette: {drawn:?}");
        };
        assert!(near(cast.bounds.x, BAR.x, 1e-6) && near(cast.bounds.width, BAR.w, 1e-6));
        let body = cast.fill.expect("a silhouette of one colour");
        assert_eq!((rgb(body.rgb), body.alpha), ("000000".to_owned(), alpha));
        let (color, width) = cast.stroke.expect("a line");
        assert_eq!(
            (rgb(color.rgb), color.alpha, width),
            ("000000".to_owned(), 1.0, 4.0)
        );
    }
}

/// How many filters of `items` lie under no other, and how many lie over each other at the most.
fn filters(items: &[Item]) -> (usize, usize) {
    items.iter().fold((0, 0), |(count, deep), item| {
        let Item::Group(group) = item else {
            return (count, deep);
        };
        let (within, below) = filters(&group.items);
        match group.filter {
            Some(_) => (count + 1, deep.max(below + 1)),
            None => (count + within, deep.max(below)),
        }
    })
}

/// A shadow is cast from the shape as its glow, its soft edge and its blur leave it, and holds none of them
/// but under its own filter.
#[test]
fn a_shadow_is_cast_from_the_shape_with_its_glow_and_its_soft_edge() {
    let inner = r#"<a:innerShdw blurRad="63500" dist="50800" dir="2700000"><a:srgbClr val="7030A0"/></a:innerShdw>"#;
    let (blur, soft) = (r#"<a:blur rad="63500"/>"#, r#"<a:softEdge rad="63500"/>"#);
    for (before, after, deep) in [
        ("", "", 1),
        (inner, "", 1),
        (GLOW, "", 2),
        (blur, "", 2),
        ("", soft, 2),
    ] {
        let drawn = shadow(&format!(
            "{RED}<a:effectLst>{before}{SHADOW}{after}</a:effectLst>"
        ));
        assert_eq!(filters(&drawn), (1, deep), "{before}{after}");
    }
}

/// Whether a clip of `items` leaves out the inside of [`BAR`], in whose own frame its shadow is drawn.
fn keeps_off_the_bar(items: &[Item]) -> bool {
    let mut kept_off = false;
    for item in items {
        item.visit(&mut |item| {
            if let Item::Group(group) = item
                && let Some(clip) = &group.clip
            {
                let corners = [(0.0, 0.0), (BAR.w, BAR.h)];
                let ends: Vec<(f64, f64)> =
                    clip.path.elements().iter().filter_map(end_of).collect();
                kept_off |= clip.rule == FillRule::EvenOdd
                    && corners.iter().all(|corner| ends.contains(corner));
            }
            Ok(())
        })
        .expect("a walk");
    }
    kept_off
}

/// The point `element` ends at.
fn end_of(element: &PathEl) -> Option<(f64, f64)> {
    match element {
        PathEl::MoveTo(end)
        | PathEl::LineTo(end)
        | PathEl::QuadTo(_, end)
        | PathEl::CubicTo(_, _, end) => Some((end.x, end.y)),
        PathEl::Close => None,
    }
}

/// The shadow of a shape without a fill is that of a filled one, opaque and with the border, but for the
/// inside of the shape, which shows what lies behind it. That of a filled one lies under it, under one whose
/// soft edge shows it too.
#[test]
fn a_shape_without_a_fill_casts_its_shadow_round_itself() {
    let line = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#;
    for (own, border) in [("", None), (line, Some(4.0))] {
        let drawn = shadow(&format!(
            "<a:noFill/>{own}<a:effectLst>{SHADOW}</a:effectLst>"
        ));
        assert!(keeps_off_the_bar(&drawn));
        let drawn = paths(&drawn);
        let [cast] = &drawn[..] else {
            panic!("one silhouette: {drawn:?}");
        };
        let body = cast.fill.expect("a silhouette of one colour");
        assert_eq!((rgb(body.rgb), body.alpha), ("000000".to_owned(), 1.0));
        assert_eq!(cast.stroke.map(|(_, width)| width), border);
    }
    for soft in ["", r#"<a:softEdge rad="63500"/>"#] {
        let whole = format!("{RED}<a:effectLst>{SHADOW}{soft}</a:effectLst>");
        assert!(!keeps_off_the_bar(&shadow(&whole)));
    }
}

/// What lies on a shape lies on its fill: one without a fill shows its border flat and in its own colour
/// under an inner shadow and a bevel, and glows by its border alone, not at all without one.
#[test]
fn a_shape_without_a_fill_shows_its_border_as_it_is() {
    let line = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#;
    let inner = r#"<a:innerShdw blurRad="63500" dist="50800" dir="2700000"><a:srgbClr val="7030A0"/></a:innerShdw>"#;
    let raised = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT w="63500" h="25400"/></a:sp3d>"#;
    let (key, bar) = bar(
        2,
        &format!("<a:noFill/>{line}<a:effectLst>{inner}</a:effectLst>{raised}"),
    );
    for items in [key, bar] {
        let drawn = paths(&items);
        let [border] = &drawn[..] else {
            panic!("the border alone: {drawn:?}");
        };
        assert!(border.fill.is_none() && !border.filtered);
        assert_eq!(
            border.stroke.map(|(color, _)| rgb(color.rgb)).as_deref(),
            Some("00B050")
        );
    }
    let glow = |own: &str| {
        let look = format!("<c:spPr><a:noFill/>{own}<a:effectLst>{GLOW}</a:effectLst></c:spPr>");
        dressed(2, &look, |chart, dresses| {
            let glow = chart.glow(dresses.whole(), &Figure::Rect(BAR));
            paths(&glow.expect("a glow"))
        })
    };
    assert!(
        glow("")
            .iter()
            .all(|path| path.fill.is_none() && path.stroke.is_none())
    );
    assert!(
        glow(line)
            .iter()
            .any(|path| path.stroke.is_some() && path.fill.is_none())
    );
}

/// A fill overlay leaves the border of a shape without a fill in its own colour, and a preset shadow lies
/// round the shape as its outer shadow does, under the border.
#[test]
fn a_shape_without_a_fill_takes_no_overlay_and_casts_its_preset_shadow_round_itself() {
    let line = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#;
    let overlay = r#"<a:fillOverlay blend="mult"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:fillOverlay>"#;
    let preset = r#"<a:prstShdw prst="shdw1" dist="76200" dir="2700000"><a:srgbClr val="C00000"/></a:prstShdw>"#;
    let hollow = |effect: &str| {
        bar(
            2,
            &format!("<a:noFill/>{line}<a:effectLst>{effect}</a:effectLst>"),
        )
    };
    let (key, column) = hollow(overlay);
    for items in [key, column] {
        let drawn = paths(&items);
        let [border] = &drawn[..] else {
            panic!("the border alone: {drawn:?}");
        };
        assert!(border.fill.is_none() && border.stroke.is_some() && !border.filtered);
    }
    let (key, column) = hollow(preset);
    for items in [key, column] {
        assert!(keeps_off_the_bar(&items) && floods(&items, "C00000"));
        let drawn = paths(&items);
        let [cast, border] = &drawn[..] else {
            panic!("a shadow and a border: {drawn:?}");
        };
        assert!(cast.fill.is_some() && cast.filtered);
        assert!(border.fill.is_none() && border.stroke.is_some() && !border.filtered);
    }
}

/// Whether a filter of `items` floods `hex`.
fn floods(items: &[Item], hex: &str) -> bool {
    groups(items).floods.iter().any(|color| rgb(*color) == hex)
}

/// A shape casts its shadow and its glow, which its key shows neither of; what lies on the shape itself
/// its key shows as well.
#[test]
fn a_key_shows_what_lies_on_its_shape_and_nothing_the_shape_casts() {
    let inner = r#"<a:innerShdw blurRad="63500" dist="50800" dir="2700000"><a:srgbClr val="7030A0"/></a:innerShdw>"#;
    let look = format!("{RED}<a:effectLst>{GLOW}{inner}{SHADOW}</a:effectLst>");
    dressed(2, &format!("<c:spPr>{look}</c:spPr>"), |chart, dresses| {
        let dress = dresses.whole();
        let figure = Figure::Rect(BAR);
        let key = chart.alone(dress, figure.clone()).expect("a key");
        let cast = chart.cast(dress, figure).expect("a shape");
        assert!(floods(&key, "7030A0") && floods(&cast.shape, "7030A0"));
        assert!(!floods(&key, "FFC000") && !floods(&key, "000000"));
        assert!(floods(&cast.shape, "FFC000") && !floods(&cast.shape, "000000"));
        assert!(floods(&cast.shadow, "000000") && !floods(&cast.shadow, "7030A0"));
    });
}

/// The boxes the first copies of the pictures that fill `items` are laid over.
fn copies(items: &[Item]) -> Vec<Rect> {
    let laid = |path: &&PathItem| match path.fill.as_ref().map(|fill| &fill.paint) {
        Some(Paint::Pattern(pattern)) => {
            let Some(Item::Picture(picture)) = pattern.items.first() else {
                panic!("a picture in the pattern");
            };
            // The pictures of a pattern stand from the corner of its tile.
            let (tile, mut dest) = (pattern.tile(), picture.dest());
            (dest.x, dest.y) = (tile.x + dest.x, tile.y + dest.y);
            let laid = pattern.transform.covering(dest);
            Some(Rect::new(laid.x, laid.y, laid.width, laid.height))
        }
        _ => None,
    };
    filled(items).iter().filter_map(laid).collect()
}

/// A picture that states a tile keeps its own size in the bar and in the key, from the corner of each; one
/// that is stretched fills them but for the insets of its `a:fillRect`.
#[test]
fn a_picture_is_tiled_at_its_own_size_and_stretched_within_its_insets() {
    let picture =
        |mode: &str| format!(r#"<a:blipFill><a:blip r:embed="rId1"/>{mode}</a:blipFill>"#);
    let tiled = picture(r#"<a:tile tx="0" ty="0" sx="50000" sy="25000" flip="none" algn="tl"/>"#);
    let inset = picture(r#"<a:stretch><a:fillRect l="25000" t="10000" r="25000"/></a:stretch>"#);
    for (look, tile) in [
        (tiled, Rect::new(BAR.x, BAR.y, 16.0, 8.0)),
        (inset, Rect::new(BAR.x + 10.0, BAR.y + 10.0, 20.0, 90.0)),
    ] {
        let (key, bar) = bar(2, &look);
        for items in [key, bar] {
            let [drawn] = copies(&items)[..] else {
                panic!("one picture");
            };
            let apart = [
                drawn.x - tile.x,
                drawn.y - tile.y,
                drawn.w - tile.w,
                drawn.h - tile.h,
            ];
            assert!(
                apart.iter().all(|by| by.abs() < 0.01),
                "{drawn:?} for {tile:?}"
            );
        }
    }
}
