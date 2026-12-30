use typecore_draw::PathEl;

use super::*;
use crate::test_support::xml;

/// The preset `name` with no adjust value of its own.
pub(crate) fn preset(name: &str) -> Geometry {
    let g: a::PresetGeometry2D = xml(&format!(
        r#"<a:prstGeom prst="{name}"><a:avLst/></a:prstGeom>"#
    ));
    Geometry::of(Some(&a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(g))))
}

/// A custom geometry of `paths`, each `(attributes, commands)`.
fn custom(paths: &[(&str, &str)]) -> Geometry {
    let list: String = paths
        .iter()
        .map(|(attrs, cmds)| format!("<a:path {attrs}>{cmds}</a:path>"))
        .collect();
    let g: a::CustomGeometry2D = xml(&format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst>{list}</a:pathLst></a:custGeom>"#
    ));
    Geometry::of(Some(&a::ShapePropertiesChoiceChoice::CustGeom(Box::new(g))))
}

/// A triangle: a closed path whose points do not lie on one line, which the
/// model would draw as its bounding box.
const DIAGONAL: &str = r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="10" y="10"/></a:lnTo><a:lnTo><a:pt x="0" y="10"/></a:lnTo><a:close/>"#;

fn diagonal(fill: &str) -> (String, &'static str) {
    (format!(r#"w="10" h="10" fill="{fill}""#), DIAGONAL)
}

fn points(path: &Path) -> Vec<(f64, f64)> {
    path.elements()
        .iter()
        .filter_map(|el| match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => Some((p.x, p.y)),
            PathEl::CubicTo(_, _, p) | PathEl::QuadTo(_, p) => Some((p.x, p.y)),
            PathEl::Close => None,
        })
        .collect()
}

fn rect(w: f64, h: f64) -> Path {
    rect_path(w, h).expect("a rectangle")
}

#[test]
fn preset_rect_dispatch() {
    let g = preset("rect");
    assert!(g.plain_rect);
    assert_eq!(
        g.drawn(100.0, 50.0, true),
        Ok(Drawn::Single(rect(100.0, 50.0)))
    );
}

#[test]
fn unknown_preset_falls_back_to_rect() {
    let g = Geometry::of(None);
    assert!(g.plain_rect);
    assert_eq!(
        g.drawn(100.0, 50.0, true),
        Ok(Drawn::Single(rect(100.0, 50.0)))
    );
}

#[test]
fn empty_custom_falls_back_to_rect() {
    let g = custom(&[]);
    assert!(!g.plain_rect);
    assert_eq!(
        g.drawn(80.0, 40.0, true),
        Ok(Drawn::Single(rect(80.0, 40.0)))
    );
}

#[test]
fn a_preset_is_drawn_from_its_definition() {
    let g = preset("ellipse");
    assert!(!g.plain_rect);
    let Ok(Drawn::Single(path)) = g.drawn(100.0, 50.0, true) else {
        panic!("one path");
    };
    let bounds = path.control_bounds();
    assert!((bounds.width - 100.0).abs() < 1e-6 && (bounds.height - 50.0).abs() < 1e-6);
    assert!(
        path.elements()
            .iter()
            .any(|el| matches!(el, PathEl::CubicTo(..))),
        "arcs become cubics"
    );
}

#[test]
fn single_custom_path_scales_to_the_box() {
    let g = custom(&[(
        r#"w="100" h="100""#,
        r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="100" y="100"/></a:lnTo><a:lnTo><a:pt x="0" y="100"/></a:lnTo><a:close/>"#,
    )]);
    let Ok(Drawn::Single(path)) = g.drawn(200.0, 100.0, false) else {
        panic!("one path");
    };
    assert_eq!(points(&path), [(0.0, 0.0), (200.0, 100.0), (0.0, 100.0)]);
}

#[test]
fn custom_path_arc_scales_radii_and_endpoint() {
    // A quarter turn clockwise from the rightmost point of a circle of
    // radius 50 ends at its bottom: (50, 100) in the path's units, scaled
    // by 2 across and 0.5 down.
    let g = custom(&[(
        r#"w="100" h="100""#,
        r#"<a:moveTo><a:pt x="100" y="50"/></a:moveTo><a:arcTo wR="50" hR="50" stAng="0" swAng="5400000"/>"#,
    )]);
    let Ok(Drawn::Single(path)) = g.drawn(200.0, 50.0, false) else {
        panic!("one path");
    };
    let end = points(&path).last().copied().expect("an end");
    assert!(
        (end.0 - 100.0).abs() < 1e-6 && (end.1 - 50.0).abs() < 1e-6,
        "{end:?}"
    );
    assert!(matches!(path.elements().last(), Some(PathEl::CubicTo(..))));
}

#[test]
fn a_norm_path_draws_alone_and_a_none_path_keeps_only_its_stroke() {
    let (attrs, cmds) = diagonal("norm");
    let norm = custom(&[(&attrs, cmds)]);
    assert!(matches!(norm.drawn(10.0, 10.0, true), Ok(Drawn::Single(_))));
    let (attrs, cmds) = diagonal("none");
    let none = custom(&[(&attrs, cmds)]);
    let Ok(Drawn::Layers { fills, strokes }) = none.drawn(10.0, 10.0, true) else {
        panic!("layers");
    };
    assert!(fills.is_empty());
    assert_eq!(strokes.len(), 1);
}

#[test]
fn the_four_shaded_modes_overlay_the_fill_in_the_order_the_standard_states() {
    // ECMA-376 section 20.1.10.37 (ST_PathFillMode) states the direction
    // and the two degrees; the amounts are PowerPoint's, measured on the
    // `can` and `cube` presets: 40 and 20 per cent.
    for (mode, level, alpha) in [
        ("lighten", 255, 0.4),
        ("lightenLess", 255, 0.2),
        ("darken", 0, 0.4),
        ("darkenLess", 0, 0.2),
    ] {
        let (attrs, cmds) = diagonal(mode);
        let g = custom(&[(&attrs, cmds)]);
        let Ok(Drawn::Layers { fills, strokes }) = g.drawn(10.0, 10.0, true) else {
            panic!("layers for {mode}");
        };
        assert_eq!(fills.len(), 1, "{mode}");
        assert_eq!(
            fills[0].1,
            Some(ResolvedColor::new(Rgb::new(level, level, level), alpha)),
            "{mode}"
        );
        assert_eq!(strokes.len(), 1, "{mode}");
    }
}

#[test]
fn a_shape_with_no_fill_has_nothing_to_shade() {
    let (a1, c1) = diagonal("darken");
    let (a2, c2) = diagonal("none");
    let g = custom(&[(&a1, c1), (&a2, c2)]);
    let Ok(Drawn::Layers { fills, strokes }) = g.drawn(10.0, 10.0, false) else {
        panic!("layers");
    };
    assert!(fills.is_empty());
    assert_eq!(strokes.len(), 2);
}

#[test]
fn a_geometry_mixing_modes_draws_each_path_its_own_way() {
    let (a1, c1) = diagonal("norm");
    let (a2, c2) = diagonal("darkenLess");
    let (a3, c3) = diagonal("none");
    let g = custom(&[(&a1, c1), (&a2, c2), (&a3, c3)]);
    let Ok(Drawn::Layers { fills, strokes }) = g.drawn(10.0, 10.0, true) else {
        panic!("layers");
    };
    // Every fill first (the norm fill, and the shaded one with its overlay),
    // then every outline.
    assert_eq!(fills.len(), 2);
    assert_eq!(fills[0].1, None);
    assert_eq!(fills[1].1, Some(ResolvedColor::new(Rgb::new(0, 0, 0), 0.2)));
    assert_eq!(strokes.len(), 3);
}

#[test]
fn a_path_that_neither_fills_nor_strokes_draws_nothing() {
    let (attrs, cmds) = (r#"w="10" h="10" fill="none" stroke="0""#, DIAGONAL);
    let (a2, c2) = diagonal("norm");
    let g = custom(&[(attrs, cmds), (&a2, c2)]);
    assert!(matches!(g.drawn(10.0, 10.0, true), Ok(Drawn::Single(_))));
}

#[test]
fn multi_custom_paths_are_layers() {
    let g = custom(&[
        (
            r#"w="100" h="100""#,
            r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="1" y="1"/></a:lnTo>"#,
        ),
        (
            r#"w="100" h="100""#,
            r#"<a:moveTo><a:pt x="50" y="50"/></a:moveTo><a:lnTo><a:pt x="51" y="51"/></a:lnTo>"#,
        ),
    ]);
    let Ok(Drawn::Layers { fills, strokes }) = g.drawn(100.0, 100.0, false) else {
        panic!("layers");
    };
    assert!(fills.is_empty());
    assert_eq!(strokes.len(), 2);
}

#[test]
fn a_path_with_no_size_of_its_own_is_in_the_shapes_emu() {
    // SlideGlance 1 read such a path's numbers as pixels; the standard
    // states them in the shape's own coordinates, which are EMU.
    let g = custom(&[(
        "",
        r#"<a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="952500" y="476250"/></a:lnTo>"#,
    )]);
    let Ok(Drawn::Single(path)) = g.drawn(100.0, 100.0, false) else {
        panic!("one path");
    };
    assert_eq!(points(&path), [(0.0, 0.0), (100.0, 50.0)]);
}

#[test]
fn the_clip_encloses_every_filled_path() {
    let (a1, c1) = diagonal("norm");
    let (a2, c2) = diagonal("none");
    let g = custom(&[(&a1, c1), (&a2, c2)]);
    let clip = g.clip(10.0, 10.0).expect("a clip");
    assert_eq!(points(&clip), [(0.0, 0.0), (10.0, 10.0), (0.0, 10.0)]);
    assert_eq!(preset("rect").clip(5.0, 6.0), Ok(rect(5.0, 6.0)));
}

/// A placeholder's geometry is evaluated for every element that takes its place.
#[test]
fn the_geometries_of_a_page_are_evaluated_from_a_bounded_number_of_parts() {
    let line = r#"<a:lnTo><a:pt x="3" y="4"/></a:lnTo>"#.repeat(98);
    let g: a::CustomGeometry2D = xml(&format!(
        r#"<a:custGeom><a:avLst/><a:gdLst><a:gd name="g" fmla="val 1"/></a:gdLst><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="10" h="10"><a:moveTo><a:pt x="0" y="0"/></a:moveTo>{line}</a:path></a:pathLst></a:custGeom>"#
    ));
    let choice = a::ShapePropertiesChoiceChoice::CustGeom(Box::new(g));
    // One path, a guide, a rectangle and ninety-nine commands.
    let mut parts = PageWork::new(250);
    let evaluated: Vec<bool> = (0..4)
        .map(|_| {
            let (geometry, held) = Geometry::within(&mut parts, Some(&choice));
            assert_eq!(geometry.plain_rect, !held);
            held
        })
        .collect();
    assert_eq!(evaluated, [true, true, false, false]);
}
