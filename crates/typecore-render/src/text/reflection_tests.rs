//! The reflections of runs against PowerPoint 16.114's pictures of them
//! (`testing/powerpoint-probes/reflections`), in points.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{GradientStop, Group, Item, Paint, Path, PathItem, Rect};
use typecore_model::schema::a;

use super::paint::solid;
use super::reflection::{RunLine, reflected};
use super::runs::PX_PER_PT;
use crate::effects::items_bbox;
use crate::error::RenderError;
use crate::fill::tight_bounds;
use crate::test_support::xml;

/// Six letters of 60 pt Arial from the left of a line of their own.
const LINE: RunLine = RunLine {
    across: (60.0, 320.4),
    em: 60.0,
    top: 30.0,
    baseline: 87.84,
    foot: 101.76,
};

fn scaled(line: RunLine) -> RunLine {
    let px = |v: f64| v * PX_PER_PT;
    RunLine {
        across: (px(line.across.0), px(line.across.1)),
        em: px(line.em),
        top: px(line.top),
        baseline: px(line.baseline),
        foot: px(line.foot),
    }
}

/// What `items` hold as their only item.
fn only(items: &[Item]) -> &Group {
    match items {
        [Item::Group(group)] => group,
        other => panic!("one group, got {other:?}"),
    }
}

/// Where a run's reflection stands and where its fade starts and ends, in points.
struct Copied {
    sides: [f64; 4],
    fade: [(f64, f64); 2],
}

/// The reflection of a run at `line` that states `attributes` and draws all of the box its picture
/// takes and more under it.
fn copy(line: RunLine, attributes: &str) -> Result<Copied, RenderError> {
    let (left, top) = (line.across.0 - 0.6 * line.em, line.top - 0.3 * line.em);
    let ink = Rect::new(
        left,
        top,
        line.across.1 + 0.6 * line.em - left,
        line.foot + 2.0 * line.em - top,
    );
    copy_of(ink, line, attributes)
}

/// The reflection of a run at `line` that states `attributes` and draws `ink`.
fn copy_of(ink: Rect, line: RunLine, attributes: &str) -> Result<Copied, RenderError> {
    let stated: a::ReflectionEffect = xml(&format!(
        r#"<a:reflection stA="80000" endA="0" endPos="100000" {attributes}/>"#
    ));
    let at = scaled(line);
    let ink = Rect::new(
        ink.x * PX_PER_PT,
        ink.y * PX_PER_PT,
        ink.width * PX_PER_PT,
        ink.height * PX_PER_PT,
    );
    let black = ResolvedColor::new(Rgb::new(0, 0, 0), 1.0);
    let run = vec![Item::Path(PathItem::filled(Path::rect(ink)?, solid(black)))];
    let out = reflected(run.clone(), &stated, at)?;
    assert_eq!(out.last(), run.last(), "the run over its reflection");
    let laid = only(&out[..out.len() - 1]);
    let faded = only(&laid.items);
    let kept = only(&faded.items);
    let clip = tight_bounds(&kept.clip.as_ref().expect("a clip").path);
    let ink = items_bbox(&kept.items).expect("ink");
    let foot = (ink.y + ink.height).min(clip.y + clip.height);
    let shown = laid
        .transform
        .covering(Rect::new(ink.x, ink.y, ink.width, foot - ink.y));
    let mask = only(&faded.mask.as_ref().expect("a fade").items);
    let [
        Item::Path(PathItem {
            fill: Some(fill), ..
        }),
    ] = mask.items.as_slice()
    else {
        panic!("a filled path, got {mask:?}");
    };
    let Paint::Linear(fade) = &fill.paint else {
        panic!("a gradient, got {fill:?}");
    };
    let pt = |v: f64| v / PX_PER_PT;
    // Where a stop of the fade lies.
    let at = |stop: Option<&GradientStop>| {
        let share = stop.expect("a stop").offset;
        (
            pt(fade.start.x + share * (fade.end.x - fade.start.x)),
            pt(fade.start.y + share * (fade.end.y - fade.start.y)),
        )
    };
    let stops = fade.stops.as_slice();
    Ok(Copied {
        sides: [
            pt(shown.x),
            pt(shown.x + shown.width),
            pt(shown.y),
            pt(shown.y + shown.height),
        ],
        fade: [at(stops.first()), at(stops.last())],
    })
}

fn near(ours: &[f64], theirs: &[f64], within: f64, what: &str) {
    assert!(
        ours.iter()
            .zip(theirs)
            .all(|(o, t)| (o - t).abs() <= within),
        "{what}: {ours:?}, {theirs:?} in PowerPoint"
    );
}

/// `@dist` moves the start of the copy from the baseline towards the foot of the line and past it,
/// `@dir` says which way the copy goes, and `@algn` names a point of the line above the baseline.
#[test]
fn a_run_is_reflected_about_its_baseline() -> Result<(), RenderError> {
    let over = r#"dir="5400000" sy="-100000" algn="bl""#;
    let along = |dir: u32| format!(r#"dist="101600" dir="{dir}" sy="-100000" algn="bl""#);
    let half = |algn: &str| format!(r#"dir="5400000" sx="50000" sy="-100000" algn="{algn}""#);
    let away = |dist: u32| format!(r#"dist="{dist}" {over}"#);
    for (stated, theirs) in [
        (over.to_owned(), [24.0, 356.4, 87.84, 164.16]),
        (away(6_350), [24.0, 356.4, 88.8, 165.84]),
        (away(50_800), [24.0, 356.4, 94.8, 178.08]),
        (away(101_600), [24.0, 356.4, 101.76, 192.0]),
        (away(254_000), [24.0, 356.4, 122.88, 234.0]),
        (along(0), [51.84, 384.48, 73.92, 164.16]),
        (along(2_700_000), [43.68, 376.08, 93.6, 183.84]),
        (along(16_200_000), [24.0, 356.4, 45.84, 136.08]),
        (half("bl"), [24.0, 190.32, 87.84, 164.16]),
        (half("b"), [107.04, 273.36, 87.84, 164.16]),
        (half("br"), [190.08, 356.4, 87.84, 164.16]),
        (half("ctr"), [107.04, 273.36, 29.76, 106.08]),
        (
            r#"dir="5400000" sy="-50000" algn="tl""#.to_owned(),
            [24.0, 356.4, 0.96, 39.12],
        ),
        (
            r#"dist="101600" dir="5400000" sy="-50000" algn="bl""#.to_owned(),
            [24.0, 356.4, 108.96, 154.08],
        ),
    ] {
        let ours = copy(LINE, &stated)?.sides;
        near(&ours, &theirs, 0.8, &stated);
    }
    Ok(())
}

/// A copy that is scaled and skewed leans as a shape's does, about a point of the run's picture, 0.6 em
/// wider than the run on either side: how far the copies of a square of Wingdings of 72 pt reached
/// (`testing/powerpoint-probes/effects-and-words`, `leaning-reflections`).
#[test]
fn a_leaning_reflection_keeps_a_point_of_the_runs_picture() -> Result<(), RenderError> {
    let em = 72.0;
    let line = RunLine {
        across: (80.0, 133.75),
        em,
        top: 50.0,
        baseline: 120.0,
        foot: 136.4,
    };
    let side = em * (1357.0 - 173.0) / 2048.0;
    let square = Rect::new(
        80.0 + em * 173.0 / 2048.0,
        120.0 - em * 1332.0 / 2048.0,
        side,
        side,
    );
    for (stated, theirs) in [
        (
            r#"sy="-100000" kx="1800000" algn="bl""#,
            [58.8, 124.56, 125.76, 167.52],
        ),
        (
            r#"sx="50000" sy="-100000" kx="1800000" algn="bl""#,
            [34.32, 79.2, 125.76, 167.52],
        ),
        (
            r#"sx="50000" sy="-50000" kx="1200000" ky="600000" algn="br""#,
            [114.24, 150.24, 107.04, 135.36],
        ),
    ] {
        let ours = copy_of(square, line, stated)?.sides;
        near(&ours, &theirs, 0.8, stated);
    }
    Ok(())
}

/// The fade starts where the copy does and ends at the top of the line, turned over. A run lower
/// than its line keeps the line's fade and depth.
#[test]
fn a_runs_reflection_fades_across_its_line() -> Result<(), RenderError> {
    let over = r#"dir="5400000" sy="-100000" algn="bl""#;
    let small = RunLine {
        across: (60.0, 125.0),
        em: 30.0,
        ..LINE
    };
    for (line, dist, start, end) in [
        (LINE, 0, 88.0, 146.0),
        (LINE, 6_350, 88.9, 147.7),
        (LINE, 50_800, 95.0, 159.8),
        (LINE, 101_600, 101.9, 174.0),
        (LINE, 254_000, 122.9, 216.2),
        (small, 0, 87.8, 147.1),
        (small, 101_600, 101.6, 174.4),
    ] {
        let fade = copy(line, &format!(r#"dist="{dist}" {over}"#))?.fade;
        near(
            &[fade[0].1, fade[1].1],
            &[start, end],
            1.6,
            &format!("{dist} EMU away"),
        );
    }
    Ok(())
}

/// How far along `@fadeDir` the fade starts and ends. It starts at the side or the corner of the
/// run's picture, and ends short of the far one by the share the picture is higher than the line.
#[test]
fn a_runs_reflection_fades_along_any_direction() -> Result<(), RenderError> {
    let three = RunLine {
        across: (60.0, 190.3),
        ..LINE
    };
    for (line, degrees, start, end) in [
        (LINE, 0_u32, 24.0, 277.4),
        (three, 0, 24.0, 179.2),
        (LINE, 45, 79.0, 299.4),
        (LINE, 180, -355.9, -102.6),
        (LINE, 270, -163.9, -104.9),
    ] {
        let stated = format!(
            r#"dir="5400000" fadeDir="{}" sy="-100000" algn="bl""#,
            degrees * 60_000
        );
        let fade = copy(line, &stated)?.fade;
        let (down, across) = libm::sincos(f64::from(degrees).to_radians());
        let along = fade.map(|(x, y)| x * across + y * down);
        near(&along, &[start, end], 1.6, &format!("{degrees} degrees"));
    }
    Ok(())
}

#[test]
fn a_run_that_draws_nothing_has_no_reflection() -> Result<(), RenderError> {
    let stated: a::ReflectionEffect = xml(r#"<a:reflection sy="-100000"/>"#);
    assert!(reflected(Vec::new(), &stated, scaled(LINE))?.is_empty());
    Ok(())
}
