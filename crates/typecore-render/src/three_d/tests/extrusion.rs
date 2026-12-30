//! A custom geometry's paths extruded into one solid, and a path stating `extrusionOk="0"`
//! left on the face.

use typecore_model::schema::a;

use super::{planes_over, rgb, sides};
use crate::fill::Notes;
use crate::geometry::{Drawn, Geometry};
use crate::page_work::PageWork;
use crate::test_support::xml;
use crate::three_d::spec::{SceneSpec, ShapeSpec};
use crate::three_d::{PAGE_PLANES, Solids};

/// A 3 by 2 in rectangle's custom geometry with a triangle cut out of it by a second path
/// filled `darken`, that path stating `ok` (an `extrusionOk`, or nothing).
fn holed(ok: &str) -> String {
    let (w, h) = (2_743_200, 1_828_800);
    format!(
        r#"<a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path w="{w}" h="{h}"><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="{w}" y="0"/></a:lnTo><a:lnTo><a:pt x="{w}" y="{h}"/></a:lnTo><a:lnTo><a:pt x="0" y="{h}"/></a:lnTo><a:close/></a:path><a:path w="{w}" h="{h}"{ok} fill="darken"><a:moveTo><a:pt x="{}" y="{}"/></a:moveTo><a:lnTo><a:pt x="{}" y="{}"/></a:lnTo><a:lnTo><a:pt x="{}" y="{}"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom>"#,
        w / 4,
        h / 4,
        w * 3 / 4,
        h / 4,
        w * 3 / 4,
        h * 3 / 4
    )
}

#[test]
fn every_path_extrusion_leaves_on_makes_one_holed_solid() {
    // PowerPoint drew the extruded triangle as a hole with the two walls
    // facing the viewer inside it, and with extrusionOk 0 as a darkened
    // triangle on the face, with no walls.
    let (w, h) = (288.0, 192.0);
    let geometry = |ok: &str| {
        let sp_pr: a::ShapeProperties = xml(&format!("<a:spPr>{}</a:spPr>", holed(ok)));
        Geometry::of(sp_pr.choice.as_ref())
    };
    let walls = |ok: &str| -> usize {
        let g = geometry(ok);
        let scene = SceneSpec {
            camera: a::PresetCameraType::IsometricTopUp,
            ..SceneSpec::default()
        };
        let shape = ShapeSpec {
            extrusion: 48.0,
            ..ShapeSpec::default()
        };
        let (mut work, mut notes) = (PageWork::new(PAGE_PLANES), Notes::new());
        let mut solids = Solids {
            work: &mut work,
            notes: &mut notes,
        };
        let path = match g.drawn_extruded(w, h, true, &mut solids).expect("drawn") {
            Some((_, solid)) => solid,
            None => match g.drawn(w, h, true).expect("drawn") {
                Drawn::Single(p) => p,
                Drawn::Layers { fills, .. } => fills[0].0.clone(),
            },
        };
        sides(planes_over(&scene, &shape, rgb(0x80_8080), &path, (w, h))).len()
    };
    let (extruded, flat) = (walls(""), walls(r#" extrusionOk="0""#));
    assert_eq!(extruded, flat + 2, "{extruded} {flat}");
}
