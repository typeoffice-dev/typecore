//! The title and legend a person moved in an extended chart (SlideGlance 1's
//! `chartex_fallback.rs`).

use typecore_draw::{Coverage, EdgeMode, Item, Point};
use typecore_model::schema::cx;

use super::{Rig, data_of, plot, space};
use crate::chart::rig::{runs_of, stroked};

/// A waterfall titled "Moved words" whose title states `offset` (a `cx:offset`, or
/// nothing).
fn titled(offset: &str) -> cx::ChartSpace {
    space(
        &data_of(&[], &[40.0, -15.0, 25.0]),
        &format!(
            r#"<cx:title><cx:tx><cx:txData><cx:v>Moved words</cx:v></cx:txData></cx:tx>{offset}</cx:title>{}"#,
            plot("waterfall", "", "")
        ),
        "",
    )
}

/// `chartex-offset.pptx`: PowerPoint 16.113 drew a title whose `<cx:offset left="0.2"
/// top="0.2">` 14.4 pt (19.2 px) right of and below the place of the same title with
/// none.
#[test]
fn a_moved_title_stands_its_offset_in_inches_from_its_place() {
    let rig = Rig::default();
    let at = |offset: &str| {
        let space = titled(offset);
        let items = rig.draw_text(&rig.read(&space), (288.0, 192.0));
        let run = runs_of(&items, "Moved words")
            .into_iter()
            .next()
            .expect("the title is drawn");
        (run.x, run.y)
    };
    let (x0, y0) = at("");
    let (x1, y1) = at(r#"<cx:offset left="0.2" top="0.2"/>"#);
    assert!((x1 - x0 - 19.2).abs() < 0.02, "{x0} {x1}");
    assert!((y1 - y0 - 19.2).abs() < 0.02, "{y0} {y1}");
    let (x2, y2) = at(r#"<cx:offset left="-0.2"/>"#);
    assert!((x0 - x2 - 19.2).abs() < 0.02, "{x0} {x2}");
    assert!((y2 - y0).abs() < 0.02, "{y0} {y2}");
}

/// Whether a group of `items` moves what it holds by `(dx, dy)` px.
fn moved_by(items: &[Item], (dx, dy): (f64, f64)) -> bool {
    items.iter().any(|i| match i {
        Item::Group(g) => {
            let o = g.transform.apply(Point::new(0.0, 0.0));
            ((o.x - dx).abs() < 1e-9 && (o.y - dy).abs() < 1e-9) || moved_by(&g.items, (dx, dy))
        }
        _ => false,
    })
}

#[test]
fn a_moved_legend_is_drawn_under_a_group_that_moves_it() {
    let rig = Rig::default();
    let with_legend = |legend: &str| {
        let space = space(
            &data_of(&[], &[40.0, -15.0, 25.0]),
            &format!("{}{legend}", plot("waterfall", "", "")),
            "",
        );
        rig.draw(&rig.read(&space), (288.0, 192.0))
    };
    let moved = (-19.2, 19.2);
    assert!(!moved_by(&with_legend("<cx:legend/>"), moved));
    assert!(moved_by(
        &with_legend(r#"<cx:legend><cx:offset left="-0.2" top="0.2"/></cx:legend>"#),
        moved
    ));
}

/// The lines of an extended chart are exactly as wide as they state, and one of width 0 is not
/// drawn: PowerPoint 16.114 drew the gridlines and the outlines of columns 0.25 px wide at 500 EMU
/// (`testing/powerpoint-probes/chartex-drawing`, `lines`).
#[test]
fn the_lines_of_an_extended_chart_are_as_wide_as_they_state() {
    let rig = Rig::default();
    let lines = |emu: i64| {
        let look = format!(
            r#"<cx:spPr><a:ln w="{emu}"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln></cx:spPr>"#
        );
        let axes = format!(
            r#"<cx:axis id="0"><cx:catScaling/>{look}</cx:axis><cx:axis id="1"><cx:valScaling/><cx:majorGridlines>{look}</cx:majorGridlines>{look}</cx:axis>"#
        );
        let bodies = r#"<cx:spPr><a:solidFill><a:srgbClr val="00FF00"/></a:solidFill><a:ln w="EMU"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln></cx:spPr>"#
            .replace("EMU", &emu.to_string());
        let plotted = plot("clusteredColumn", "", &axes).replacen(
            "<cx:dataLabels/>",
            &format!("{bodies}<cx:dataLabels/>"),
            1,
        );
        let space = space(&data_of(&[], &[4.0, 1.5, 2.5]), &plotted, "");
        stroked(&rig.draw(&rig.read(&space), (288.0, 192.0)), "123456")
    };
    for (emu, px) in [(500, 0.052), (12_700, 4.0 / 3.0)] {
        let drawn = lines(emu);
        assert!(drawn.len() >= 5, "{} lines at {emu} EMU", drawn.len());
        for one in &drawn {
            let width = one.stroke.expect("a line").1;
            assert!((width - px).abs() < 1e-3, "{width} at {emu} EMU");
            assert_eq!(one.edges, (EdgeMode::Smooth, Some(Coverage::Area)));
        }
    }
    assert_eq!(lines(0).len(), 0, "no line of width 0");
}
