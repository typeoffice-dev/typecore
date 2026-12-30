use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, Clip, EdgeMode, Fill, FillRule, GradientStop, Item, LinearGradient, MaskKind, Paint,
    Path, PathBuilder, PathItem, Point, Spread, Stops,
};
use typecore_model::schema::a;

use super::{Coat, Cover, coated, veil};
use crate::fill::Notes;
use crate::page_work::PageWork;
use crate::spec::FillSpec;
use crate::three_d::budget::Solids;
use crate::three_d::scene::Stage;
use crate::three_d::spec::{BevelSpec, SceneSpec, ShapeSpec};
use crate::three_d::{Outline, ThreeD};

/// The size of the drawing the coats lie on and the width of its bevel, px.
const SIZE: (f64, f64) = (120.0, 80.0);
const BEVEL: f64 = 12.0;
const PLANES: u64 = 10_000;

const RED: ResolvedColor = ResolvedColor {
    rgb: Rgb {
        r: 200,
        g: 40,
        b: 40,
    },
    alpha: 1.0,
};
const BLUE: ResolvedColor = ResolvedColor {
    rgb: Rgb {
        r: 40,
        g: 40,
        b: 200,
    },
    alpha: 1.0,
};

/// A round bevel under three lights, the strongest from above.
fn raised() -> ThreeD {
    ThreeD {
        scene: SceneSpec {
            camera: a::PresetCameraType::OrthographicFront,
            rig: a::LightRigType::ThreePt,
            direction: a::LightRigDirection::T,
            ..SceneSpec::default()
        },
        shape: ShapeSpec {
            bevel_top: Some(BevelSpec {
                preset: a::BevelPresetType::Circle,
                width: BEVEL,
                height: BEVEL,
            }),
            ..ShapeSpec::default()
        },
        ..ThreeD::default()
    }
}

fn rect(left: f64, right: f64) -> Path {
    let mut path = PathBuilder::new();
    path.move_to(left, 0.0)
        .line_to(right, 0.0)
        .line_to(right, SIZE.1)
        .line_to(left, SIZE.1)
        .close();
    path.finish().expect("a path")
}

fn painted(path: Path, paint: Paint) -> Item {
    let rule = FillRule::NonZero;
    Item::Path(PathItem::filled(path, Fill { paint, rule }))
}

fn coat(items: Vec<Item>, cover: Cover) -> Coat {
    Coat {
        items,
        from: 0.0,
        to: f64::INFINITY,
        about: ResolvedColor::opaque(Rgb::new(0x80, 0x80, 0x80)),
        cover,
    }
}

fn whole(paint: Paint) -> Vec<Item> {
    vec![painted(rect(0.0, SIZE.0), paint)]
}

/// Red at the left and blue at the right.
fn across() -> Paint {
    let stop = |offset, color| GradientStop { offset, color };
    Paint::Linear(Box::new(LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(SIZE.0, 0.0),
        stops: Stops::new(vec![stop(0.0, RED), stop(1.0, BLUE)]).expect("stops"),
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    }))
}

/// `coats` on the solid, which may take `planes`, and what the drawing notes.
fn drawn(coats: Vec<Coat>, planes: u64) -> (Vec<Item>, Notes) {
    let path = rect(0.0, SIZE.0);
    let clip = Clip {
        path: path.clone(),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    };
    let fill = FillSpec::Solid(RED);
    let outline = Outline {
        paths: &[&path],
        strokes: &[&path],
        clip: &clip,
        fill: &fill,
        line: None,
        widest: None,
        width: SIZE.0,
        height: SIZE.1,
    };
    let (mut work, mut notes) = (PageWork::new(planes), Notes::new());
    let mut solids = Solids {
        work: &mut work,
        notes: &mut notes,
    };
    let items = coated(&raised(), &outline, coats, &mut solids).expect("a lit drawing");
    (items, notes)
}

/// The strips of the bevel among `items`: the way each faces from the middle and the stops across it.
fn strips(items: &[Item]) -> Vec<((f64, f64), Vec<GradientStop>)> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Group(group) => strips(&group.items),
            Item::Path(path) => match path.fill.as_ref().map(|fill| &fill.paint) {
                Some(Paint::Linear(run)) if run.stops.as_slice().len() > 2 => {
                    let (dx, dy) = (run.start.x - run.end.x, run.start.y - run.end.y);
                    vec![((dx, dy), run.stops.as_slice().to_vec())]
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        })
        .collect()
}

/// The opacity of each group of `items` that is not opaque or lies in a mask, and of the others.
fn covers(items: &[Item]) -> Vec<f64> {
    let cover = |item: &Item| match item {
        Item::Group(group) => group.opacity.get(),
        _ => 1.0,
    };
    items.iter().map(cover).collect()
}

/// The fill of a clear column lets as much through on its bevel as on its face: the strips lie with the face
/// under one opacity and are opaque there.
#[test]
fn a_clear_fill_is_as_clear_on_its_bevel() {
    let (items, _) = drawn(
        vec![coat(whole(Paint::Solid(RED)), Cover::Even(0.5))],
        PLANES,
    );
    assert_eq!(covers(&items), [0.5]);
    let strips = strips(&items);
    assert_eq!(strips.len(), 4);
    assert!(
        strips
            .iter()
            .flat_map(|(_, stops)| stops)
            .all(|stop| stop.color.alpha == 1.0)
    );
}

/// An opaque border over a clear fill stays opaque, and lies on the outer part of the bevel alone.
#[test]
fn a_border_keeps_its_own_cover_over_a_clear_fill() {
    let fill = coat(whole(Paint::Solid(RED)), Cover::Even(0.5));
    let border = Coat {
        to: BEVEL / 4.0,
        ..coat(whole(Paint::Solid(BLUE)), Cover::Even(1.0))
    };
    let (items, _) = drawn(vec![fill, border], PLANES);
    assert_eq!(covers(&items), [0.5, 1.0]);
    let ends = |item: &Item| {
        let strips = strips(std::slice::from_ref(item));
        let last =
            |(_, stops): &((f64, f64), Vec<GradientStop>)| stops.last().expect("a stop").offset;
        strips.iter().map(last).fold(0.0, f64::max)
    };
    assert_eq!((ends(&items[0]), ends(&items[1])), (1.0, 0.25));
}

/// A fill whose cover is not even is drawn opaque behind the mask of what it covers.
#[test]
fn an_uneven_fill_is_masked_by_what_it_covers() {
    let held = whole(Paint::Solid(ResolvedColor::new(RED.rgb, 0.25)));
    let (items, _) = drawn(vec![coat(whole(across()), Cover::As(held.clone()))], PLANES);
    let [Item::Group(group)] = items.as_slice() else {
        panic!("one group: {items:?}");
    };
    let mask = group.mask.as_ref().expect("a mask");
    assert_eq!((mask.kind, &mask.items), (MaskKind::Alpha, &held));
}

/// A strip along which the fill keeps one colour is painted in that colour, lit; along the others the fill
/// itself shows through a veil.
#[test]
fn a_gradient_runs_on_through_the_bevel() {
    let (items, _) = drawn(vec![coat(whole(across()), Cover::Even(1.0))], PLANES);
    let mut sides = 0;
    for ((dx, dy), stops) in strips(&items) {
        let veiled = stops.iter().any(|stop| stop.color.alpha < 1.0);
        assert_eq!(veiled, dx.abs() < dy.abs(), "{dx} {dy}");
        if !veiled {
            sides += 1;
            let middle = stops[stops.len() / 2].color.rgb;
            assert_eq!(middle.r > middle.b, dx < 0.0, "{dx} {middle:?}");
        }
    }
    assert_eq!(sides, 2);
}

/// Of a drawing of many colours every strip is a veil.
#[test]
fn a_picture_shows_through_every_strip() {
    let halves = [(0.0, 60.0, RED), (60.0, SIZE.0, BLUE)];
    let halves = halves.map(|(from, to, colour)| painted(rect(from, to), Paint::Solid(colour)));
    let (items, _) = drawn(vec![coat(halves.to_vec(), Cover::Even(1.0))], PLANES);
    let strips = strips(&items);
    assert!(strips.len() >= 4);
    assert!(
        strips
            .iter()
            .all(|(_, stops)| stops.iter().any(|stop| stop.color.alpha < 1.0))
    );
}

/// What a veil lies over takes the light it is made for, within a level.
#[test]
fn a_veil_takes_one_light_to_another() {
    let stage = Stage::of(&raised(), SIZE.0, SIZE.1);
    let lit = |x: f64, y: f64| {
        let normal = [x, y, libm::sqrt(1.0 - x * x - y * y)];
        stage.lighting.shade_seen(normal, [0.0, 0.0, 1.0])
    };
    let face = stage.face_shade();
    for (x, y) in [(0.0, -0.7), (0.0, 0.7), (0.7, 0.0), (-0.5, -0.5)] {
        let strip = lit(x, y);
        for colour in [RED, BLUE, ResolvedColor::opaque(Rgb::new(250, 240, 90))] {
            let laid = veil(&face, &strip, colour);
            let (under, wanted) = (face.apply(colour).rgb, strip.apply(colour).rgb);
            let shown =
                |v: u8, u: u8| f64::from(v) * laid.alpha + f64::from(u) * (1.0 - laid.alpha);
            for (v, u, w) in [
                (laid.rgb.r, under.r, wanted.r),
                (laid.rgb.g, under.g, wanted.g),
                (laid.rgb.b, under.b, wanted.b),
            ] {
                assert!(
                    (shown(v, u) - f64::from(w)).abs() <= 1.5,
                    "{x} {y} {colour:?} {laid:?}"
                );
            }
        }
    }
}

/// A page that has no planes left draws the shape lit and flat, and says so.
#[test]
fn a_shape_past_the_planes_of_the_page_is_flat() {
    let (items, notes) = drawn(vec![coat(whole(Paint::Solid(RED)), Cover::Even(1.0))], 0);
    assert!(strips(&items).is_empty() && !items.is_empty());
    assert_eq!(notes.len(), 1, "{notes:?}");
}
