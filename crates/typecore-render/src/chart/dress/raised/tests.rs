use typecore_draw::{Item, Paint, PathItem};

use crate::chart::dress::drawn::{Figure, Shape};
use crate::chart::dress::tests::{RED, dressed};
use crate::chart::rig::near;
use crate::chart::scale::Rect;
use crate::effects::items_bbox;

/// Two bars and the box round them.
const LEFT: Rect = Rect {
    x: 10.0,
    y: 60.0,
    w: 40.0,
    h: 60.0,
};
const RIGHT: Rect = Rect { x: 110.0, ..LEFT };
const BOTH: Rect = Rect { w: 140.0, ..LEFT };

/// A round edge 8 px wide.
const ROUND: &str = r#"<a:sp3d><a:bevelT w="76200" h="25400"/></a:sp3d>"#;

/// A scene seen through `camera`.
fn scene(camera: &str) -> String {
    format!(
        r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#
    )
}

/// What `bar` draws where its series states `look`, as one with the bars in the box `among`.
fn bar(look: &str, bar: Rect, among: Option<Rect>) -> Vec<Item> {
    dressed(2, &format!("<c:spPr>{look}</c:spPr>"), |chart, dresses| {
        let shape = Shape {
            among,
            ..Shape::from(Figure::Rect(bar))
        };
        let drawn = chart.dressed(dresses.whole(), shape).expect("a bar");
        [drawn.body, drawn.border].concat()
    })
}

/// The middle of what `items` draw.
fn middle(items: &[Item]) -> (f64, f64) {
    let drawn = items_bbox(items).expect("a box");
    (drawn.x + drawn.width / 2.0, drawn.y + drawn.height / 2.0)
}

/// Bars drawn as one are turned about the middle of the box round them all, a bar by itself about its own.
#[test]
fn bars_drawn_as_one_are_turned_as_one() {
    let look = format!("{RED}{}{ROUND}", scene("isometricTopUp"));
    let own = middle(&bar(&look, LEFT, None));
    assert!(near(own.0, 30.0, 4.0) && near(own.1, 90.0, 4.0), "{own:?}");
    let [left, right] = [LEFT, RIGHT].map(|at| middle(&bar(&look, at, Some(BOTH))));
    let half = (
        f64::midpoint(left.0, right.0),
        f64::midpoint(left.1, right.1),
    );
    assert!(
        near(half.0, 80.0, 4.0) && near(half.1, 90.0, 4.0),
        "{half:?}"
    );
    assert!((left.1 - right.1).abs() > 20.0, "{left:?} {right:?}");
}

/// The paths of `items` painted in a gradient across a strip of the bevel, more than one of which lie
/// round a shape.
fn strips(items: &[Item]) -> Vec<PathItem> {
    let run = |item: &PathItem| {
        let fill = item.fill.as_ref().map(|fill| &fill.paint);
        matches!(fill, Some(Paint::Linear(run)) if run.stops.as_slice().len() > 2)
    };
    let drawn = items.iter().flat_map(|item| match item {
        Item::Path(path) if run(path) => vec![path.clone()],
        Item::Group(group) => strips(&group.items),
        _ => Vec::new(),
    });
    drawn.collect()
}

/// A bevel begins at the outer edge of the border and runs over it, on the bars and on their key.
#[test]
fn a_bevel_begins_at_the_outer_edge_of_the_border() {
    let line = r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln>"#;
    // Four strips lie over the fill and four more over the border.
    for (line, out, count) in [("", 0.0, 4), (line, 2.0, 8)] {
        let look = format!("{RED}{line}{}{ROUND}", scene("orthographicFront"));
        let strips = strips(&bar(&look, LEFT, None));
        assert_eq!(strips.len(), count, "{line}");
        let strips: Vec<Item> = strips.into_iter().map(Item::Path).collect();
        let round = items_bbox(&strips).expect("a box");
        for (got, want) in [
            (round.x, LEFT.x - out),
            (round.y, LEFT.y - out),
            (round.width, LEFT.w + 2.0 * out),
            (round.height, LEFT.h + 2.0 * out),
        ] {
            assert!(near(got, want, 1.0), "{line}: {round:?}");
        }
    }
}

/// A scene that looks straight at a shape leaves it as it is, and lights its face where the shape states an
/// `a:sp3d`, an empty one too.
#[test]
fn a_scene_alone_does_not_light_a_shape() {
    let drawn = |look: &str| bar(&format!("{RED}{look}"), LEFT, None);
    let scene = scene("orthographicFront");
    assert_eq!(drawn(&scene), drawn(""));
    let harsh = scene.replace("threePt", "harsh");
    assert_eq!(drawn(&harsh), drawn(""));
    assert_ne!(drawn(&format!("{harsh}<a:sp3d/>")), drawn(""));
}
