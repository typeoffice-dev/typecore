//! What a stated geometry holds, counted before it is read: the same element is read again for
//! every shape that inherits it, and its names, formulas and operands are copied each time.

use std::collections::BTreeMap;

use typecore_ooxml::value::AdjCoordinate;

use super::{Definition, guide_list, of_choice, text_edges};
use crate::schema::a;

/// The bytes of a name, a formula or an operand that are copied and looked up in the time one
/// more part takes. A formula as PowerPoint writes one is two of them.
const PART_BYTES: usize = 32;

/// The most parts the guides of a geometry may have for its text rectangle to be evaluated from
/// them; its text stands in the whole box past them. A preset has a few dozen guides.
const MOST_TEXT_PARTS: usize = 1 << 12;

/// The edges of the box a shape stands in, by the names the standard gives them.
const BOX_EDGES: [[&str; 2]; 4] = [["l", "0"], ["t", "0"], ["r", "r"], ["b", "b"]];

fn text(value: Option<&String>) -> usize {
    value.map_or(0, String::len)
}

fn coordinate(value: Option<&AdjCoordinate>) -> usize {
    match value {
        Some(AdjCoordinate::Guide(name)) => name.len(),
        Some(AdjCoordinate::Emu(_)) | None => 0,
    }
}

fn point(at: Option<&a::AdjPoint2D>) -> usize {
    at.map_or(0, |p| coordinate(p.x.as_ref()) + coordinate(p.y.as_ref()))
}

/// One part, with the bytes `bytes` of the names it is written with.
fn part(bytes: usize) -> usize {
    1 + bytes / PART_BYTES
}

fn guides(list: Option<&a::GeomGuideList>) -> usize {
    let guides = list.into_iter().flat_map(|l| &l.gd);
    guides
        .map(|g| part(text(g.name.as_ref()) + text(g.fmla.as_ref())))
        .sum()
}

fn handle(handle: &a::AdjustHandleListChoiceChoice) -> usize {
    use a::AdjustHandleListChoiceChoice as Handle;
    part(match handle {
        Handle::AhXY(h) => {
            let bounds = [&h.min_x, &h.max_x, &h.min_y, &h.max_y];
            text(h.gd_ref_x.as_ref())
                + text(h.gd_ref_y.as_ref())
                + bounds.map(|v| coordinate(v.as_ref())).iter().sum::<usize>()
                + point(h.pos.as_deref())
        }
        Handle::AhPolar(h) => {
            let named = [&h.gd_ref_r, &h.gd_ref_ang, &h.min_ang, &h.max_ang];
            named.map(|v| text(v.as_ref())).iter().sum::<usize>()
                + coordinate(h.min_r.as_ref())
                + coordinate(h.max_r.as_ref())
                + point(h.pos.as_deref())
        }
    })
}

fn command(command: &a::Path2DChoiceChoice) -> usize {
    use a::Path2DChoiceChoice as Command;
    let points = |points: &[a::AdjPoint2D], most: usize| {
        points
            .iter()
            .rev()
            .take(most)
            .map(|p| part(point(Some(p))))
            .sum::<usize>()
    };
    match command {
        Command::MoveTo(m) => part(point(m.pt.as_deref())),
        Command::LnTo(m) => part(point(m.pt.as_deref())),
        Command::ArcTo(m) => part(
            coordinate(m.w_r.as_ref())
                + coordinate(m.h_r.as_ref())
                + text(m.st_ang.as_ref())
                + text(m.sw_ang.as_ref()),
        ),
        Command::QuadBezTo(m) => 1 + points(&m.pt, 2),
        Command::CubicBezTo(m) => 1 + points(&m.pt, 3),
        Command::Close(_) => 1,
    }
}

fn edges(rect: &a::GeomRect) -> usize {
    let edges = [&rect.l, &rect.t, &rect.r, &rect.b];
    part(edges.map(|v| coordinate(v.as_ref())).iter().sum())
}

/// What reading and evaluating the geometry `choice` states grows with: its guides, handles,
/// sites and path commands, each with a share for the bytes it is written with.
pub fn stated_parts(choice: &a::ShapePropertiesChoiceChoice) -> usize {
    match choice {
        a::ShapePropertiesChoiceChoice::PrstGeom(g) => guides(g.av_lst.as_deref()),
        a::ShapePropertiesChoiceChoice::CustGeom(g) => {
            let handles = g.ah_lst.iter().flat_map(|l| &l.choice);
            let sites = g.cxn_lst.iter().flat_map(|l| &l.cxn);
            let paths = g.path_lst.iter().flat_map(|l| &l.path);
            guides(g.av_lst.as_deref())
                + guides(g.gd_lst.as_deref())
                + handles.map(handle).sum::<usize>()
                + g.rect.as_deref().map_or(0, edges)
                + sites
                    .map(|c| part(text(c.ang.as_ref()) + point(c.pos.as_deref())))
                    .sum::<usize>()
                + paths
                    .map(|p| 1 + p.choice.iter().map(command).sum::<usize>())
                    .sum::<usize>()
        }
    }
}

/// What the text rectangle of the geometry `choice` is evaluated from ([`Definition::text_rect`]),
/// with its adjust values: a preset, or the guides and the rectangle of a custom geometry without
/// its handles, sites and paths. `None` where the text stands in the whole box: a custom geometry
/// that states no rectangle or the box's own edges, and one whose guides are too many to be
/// evaluated for every shape.
pub fn of_text(
    choice: &a::ShapePropertiesChoiceChoice,
) -> Option<(Definition, BTreeMap<String, f64>)> {
    let g = match choice {
        a::ShapePropertiesChoiceChoice::PrstGeom(g) => {
            return (guides(g.av_lst.as_deref()) <= MOST_TEXT_PARTS)
                .then(|| of_choice(choice))
                .flatten();
        }
        a::ShapePropertiesChoiceChoice::CustGeom(g) => g,
    };
    let stated = g.rect.as_deref()?;
    let parts = guides(g.av_lst.as_deref()) + guides(g.gd_lst.as_deref()) + edges(stated);
    if parts > MOST_TEXT_PARTS {
        return None;
    }
    let rect = text_edges(stated);
    let whole = rect
        .iter()
        .zip(BOX_EDGES)
        .all(|(edge, names)| names.contains(&edge.as_str()));
    let lists = [g.av_lst.as_deref(), g.gd_lst.as_deref()];
    let mut named = lists.into_iter().flatten().flat_map(|l| &l.gd);
    let moved = named.any(|g| {
        let edge = |name: &String| ["l", "t", "r", "b"].contains(&name.as_str());
        g.name.as_ref().is_some_and(edge)
    });
    if whole && !moved {
        return None;
    }
    let definition = Definition {
        name: String::new(),
        av: guide_list(g.av_lst.as_deref()),
        gd: guide_list(g.gd_lst.as_deref()),
        ah: Vec::new(),
        rect: Some(rect),
        cxn: Vec::new(),
        paths: Vec::new(),
    };
    Some((definition, BTreeMap::new()))
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::*;
    use crate::geometry::{PathCommand, custom};

    const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    fn read(inside: &str) -> a::CustomGeometry2D {
        read_fragment(format!("<a:custGeom {NS}>{inside}</a:custGeom>").as_bytes())
            .expect("a custom geometry")
    }

    fn choice(inside: &str) -> a::ShapePropertiesChoiceChoice {
        a::ShapePropertiesChoiceChoice::CustGeom(Box::new(read(inside)))
    }

    #[test]
    fn every_part_of_a_geometry_is_counted_with_its_bytes() {
        let name = "n".repeat(10 * PART_BYTES);
        for (inside, parts) in [
            (String::new(), 0),
            (
                r#"<a:gdLst><a:gd name="a" fmla="val 1"/></a:gdLst>"#.into(),
                1,
            ),
            (
                format!(r#"<a:avLst><a:gd name="{name}" fmla="val 1"/></a:avLst>"#),
                11,
            ),
            (
                format!(r#"<a:gdLst><a:gd name="a" fmla="val {name}"/></a:gdLst>"#),
                11,
            ),
            (
                format!(
                    r#"<a:ahLst>{}</a:ahLst>"#,
                    format!(r#"<a:ahXY gdRefX="{name}"><a:pos x="0" y="{name}"/></a:ahXY>"#)
                        .repeat(3)
                ),
                3 * 21,
            ),
            (
                format!(r#"<a:cxnLst><a:cxn ang="{name}"><a:pos x="0" y="0"/></a:cxn></a:cxnLst>"#),
                11,
            ),
            (format!(r#"<a:rect l="{name}" t="0" r="r" b="b"/>"#), 11),
            (
                format!(
                    r#"<a:pathLst><a:path><a:moveTo><a:pt x="{name}" y="0"/></a:moveTo><a:arcTo wR="1" hR="1" stAng="{name}" swAng="0"/><a:close/></a:path></a:pathLst>"#
                ),
                1 + 11 + 11 + 1,
            ),
        ] {
            assert_eq!(
                stated_parts(&choice(&inside)),
                parts,
                "{}",
                &inside[..inside.len().min(60)]
            );
        }
    }

    /// A curve stating very many points is the line to its last one, and counts as no more.
    #[test]
    fn a_curve_holds_the_points_it_has() {
        let points: String = (0..100_000)
            .map(|x| format!(r#"<a:pt x="{x}" y="0"/>"#))
            .collect();
        for (curve, most) in [("quadBezTo", 2), ("cubicBezTo", 3)] {
            let inside = format!(
                r#"<a:pathLst><a:path><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:{curve}>{points}</a:{curve}></a:path></a:pathLst>"#
            );
            assert_eq!(stated_parts(&choice(&inside)), 1 + 1 + 1 + most);
            let paths = custom(&read(&inside)).paths(10.0, 10.0, &BTreeMap::new());
            assert_eq!(paths[0].commands[1..], [PathCommand::LineTo(99_999.0, 0.0)]);
        }
    }

    #[test]
    fn the_text_of_a_geometry_reads_its_guides_and_no_more() {
        let own = |guides: usize, rect: &str| {
            let filler = r#"<a:gd name="x" fmla="val 1"/>"#.repeat(guides);
            let inside = format!(
                r#"<a:gdLst><a:gd name="in" fmla="*/ w 1 4"/>{filler}</a:gdLst>{rect}<a:pathLst><a:path><a:close/></a:path></a:pathLst>"#
            );
            of_text(&choice(&inside))
        };
        let (definition, adjust) = own(0, r#"<a:rect l="in" t="0" r="r" b="b"/>"#).expect("read");
        assert_eq!(definition.command_count(), 0);
        assert_eq!(definition.text_rect(400.0, 100.0, &adjust).left, 100.0);
        assert!(own(0, r#"<a:rect l="0" t="t" r="r" b="b"/>"#).is_none());
        assert!(own(0, "").is_none());
        assert!(own(MOST_TEXT_PARTS, r#"<a:rect l="in" t="0" r="r" b="b"/>"#).is_none());
    }
}
