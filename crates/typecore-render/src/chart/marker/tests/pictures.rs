//! Markers that show a picture.

use typecore_color::Rgb;
use typecore_draw::{Item, Paint};
use typecore_model::chart::{ChartMarker, MarkerSymbol, ShapeLook};
use typecore_model::resolve::Fill;
use typecore_model::schema::a;

use super::{chart, drawn, marker, of_marker};
use crate::chart::common::pt_px;
use crate::chart::rig::{Rig, near, paths};
use crate::fill::tight_bounds;
use crate::test_support::{png, xml};

/// A marker of the symbol `picture` that states the picture fill `fill` and `size`.
fn picture_marker<'a>(fill: &'a a::BlipFillProperties, size: Option<u32>) -> ChartMarker<'a> {
    ChartMarker {
        look: Some(ShapeLook {
            fill: Some(Fill::Picture(fill)),
            ..ShapeLook::default()
        }),
        ..marker(MarkerSymbol::Picture, size)
    }
}

/// A `picture` marker is its picture as large as the file says it is, whatever the size it states, with
/// the outline of any marker round it. Its key draws the whole of it, the longer side as long as the
/// longest marker, and a label keeps clear of half its longer side.
///
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `symbols`): 64 by 64 px at 144 dpi
/// 32 pt across at the sizes 2, 5, 12, 24, 40 and 72 and at none, 96 by 48 px 48 by 24 pt and 10 by 5 in a
/// key under names of 18 pt, and 64 by 64 at 96 dpi 48 pt across.
#[test]
fn a_picture_marker_is_as_large_as_its_picture() {
    let fill = xml::<a::BlipFillProperties>(
        r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#,
    );
    let c = chart(1, 9_525);
    let shown = |rig: &Rig, size: Option<u32>, most: f64| {
        of_marker(
            rig,
            &c,
            0,
            Some(&picture_marker(&fill, size)),
            |chart, marker| {
                let clear = marker.clearance();
                let items = marker.within(most).drawn(chart, (100.0, 100.0));
                let items = items.expect("a marker");
                let drawn = paths(&items);
                let picture = drawn
                    .iter()
                    .find(|path| path.pattern)
                    .expect("a picture")
                    .bounds;
                assert!(near(picture.x + picture.width / 2.0, 100.0, 1e-9));
                assert!(near(picture.y + picture.height / 2.0, 100.0, 1e-9));
                let line = drawn
                    .iter()
                    .find_map(|path| path.stroke)
                    .expect("an outline");
                assert_eq!(line.0.rgb, Rgb::new(0xAA, 0xAA, 0xAA));
                [picture.width, picture.height, clear].map(|px| px / pt_px(1.0))
            },
        )
    };
    let agree = |drawn: [f64; 3], theirs: [f64; 3]| {
        let close = drawn
            .iter()
            .zip(theirs)
            .all(|(ours, theirs)| near(*ours, theirs, 1e-3));
        assert!(close, "{drawn:?} for {theirs:?}");
    };
    let square = Rig::with_picture(png(64, 64, 8, 2, None));
    for size in [None, Some(2), Some(5), Some(24), Some(72), Some(u32::MAX)] {
        agree(shown(&square, size, f64::INFINITY), [32.0, 32.0, 16.0]);
    }
    let wide = Rig::with_picture(png(96, 48, 8, 2, None));
    agree(shown(&wide, Some(24), f64::INFINITY), [48.0, 24.0, 24.0]);
    agree(shown(&wide, Some(24), pt_px(10.0)), [10.0, 5.0, 24.0]);
    let coarse = Rig::with_picture(png(64, 64, 8, 2, Some(3_780)));
    agree(shown(&coarse, Some(24), f64::INFINITY), [48.0, 48.0, 24.0]);
}

/// A `picture` marker that states no picture draws nothing, one in a colour or without a fill too:
/// PowerPoint 16.114 for Mac left such points without a marker, their stated outline with it
/// (`testing/powerpoint-probes/chart-styles`, `symbols`).
#[test]
fn a_picture_marker_without_a_picture_draws_nothing() {
    let red = xml::<a::SolidColorFillProperties>(
        r#"<a:solidFill><a:srgbClr val="C00000"/></a:solidFill>"#,
    );
    let c = chart(1, 9_525);
    for fill in [None, Some(Fill::None), Some(Fill::Solid(&red))] {
        let stated = ChartMarker {
            look: Some(ShapeLook {
                fill,
                ..ShapeLook::default()
            }),
            ..marker(MarkerSymbol::Picture, Some(24))
        };
        assert!(drawn(&Rig::default(), &c, 0, Some(&stated)).is_empty());
    }
}

/// A marker shows its whole picture stretched over it, one that states `a:tile` too: PowerPoint 16.114 for
/// Mac laid a picture tiled at a quarter of its size over square markers once
/// (`testing/powerpoint-probes/chart-styles`, `own`).
#[test]
fn a_tiled_picture_covers_the_marker_whole() {
    let fill = xml::<a::BlipFillProperties>(
        r#"<a:blipFill><a:blip r:embed="rId1"/><a:tile tx="0" ty="0" sx="25000" sy="25000" flip="none" algn="tl"/></a:blipFill>"#,
    );
    let rig = Rig::with_picture(png(32, 32, 8, 2, None));
    for symbol in [MarkerSymbol::Square, MarkerSymbol::Picture] {
        let mut tiled = marker(symbol, Some(20));
        tiled.look = Some(ShapeLook {
            fill: Some(Fill::Picture(&fill)),
            ..ShapeLook::default()
        });
        let items = drawn(&rig, &chart(1, 9_525), 0, Some(&tiled));
        let mut cells = Vec::new();
        for item in &items {
            item.visit(&mut |item| {
                if let Item::Path(path) = item
                    && let Some(Paint::Pattern(pattern)) = path.fill.as_ref().map(|f| &f.paint)
                {
                    let laid = tight_bounds(&path.path);
                    cells.push((
                        pattern.items.len(),
                        pattern.transform.covering(pattern.tile()),
                        laid,
                    ));
                }
                Ok(())
            })
            .expect("a walk");
        }
        let [(copies, cell, marker)] = cells[..] else {
            panic!("one painted picture: {cells:?}");
        };
        assert_eq!(copies, 1, "{symbol:?}");
        for (cell, marker) in [
            (cell.x, marker.x),
            (cell.y, marker.y),
            (cell.width, marker.width),
            (cell.height, marker.height),
        ] {
            assert!(near(cell, marker, 1e-6), "{symbol:?}: {cells:?}");
        }
    }
}
