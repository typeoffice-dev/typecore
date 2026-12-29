//! The 3D format read from the schema.

use typecore_model::resolve::{Applied, AppliedShape, Source, Themed};

use crate::test_support::{with_paints, xml};

use super::*;

fn own<'a, T>(value: T) -> Applied<'a, T> {
    Applied::new(value, Source::Own)
}

fn read_xml(sp_pr: &str) -> Option<ThreeD> {
    let sp_pr: a::ShapeProperties = xml(&format!("<a:spPr>{sp_pr}</a:spPr>"));
    let solid = sp_pr.sp3d.as_deref().map(|value| Themed {
        value,
        placeholder_color: None,
    });
    let applied = AppliedShape {
        scene: sp_pr.scene3d.as_deref().map(own),
        solid: solid.map(own),
        ..AppliedShape::default()
    };
    with_paints(|paints| read(paints, &applied).expect("a 3D format"))
}

#[test]
fn a_shape_with_no_scene_has_no_3d_format() {
    assert_eq!(read_xml(""), None);
    // PowerPoint drew a 9 pt angle bevel with no a:scene3d as the plain
    // shape.
    assert_eq!(
        read_xml(r#"<a:sp3d><a:bevelT prst="angle" w="114300" h="114300"/></a:sp3d>"#),
        None
    );
}

#[test]
fn a_token_the_schema_does_not_name_reads_as_its_default() {
    let got = read_xml(
        r#"<a:scene3d><a:camera prst="bogus"/><a:lightRig rig="bogus" dir="bogus"/></a:scene3d><a:sp3d prstMaterial="bogus"><a:bevelT prst="bogus"/><a:extrusionClr><a:srgbClr val="2F5597"/></a:extrusionClr></a:sp3d>"#,
    )
    .expect("a scene");
    assert_eq!(got.scene, SceneSpec::default());
    assert_eq!(got.shape.material, a::PresetMaterialType::WarmMatte);
    assert_eq!(got.shape.bevel_top, Some(BevelSpec::default()));
    assert_eq!(got.shape.extrusion_color, Some(rgb(0x2F_5597)));
}

#[test]
fn a_scene_reads_its_camera_turn_and_field_of_view_in_degrees() {
    let got = read_xml(
        r#"<a:scene3d><a:camera prst="perspectiveLeft" fov="5400000"><a:rot lat="1200000" lon="19800000" rev="0"/></a:camera><a:lightRig rig="harsh" dir="br"><a:rot lat="0" lon="0" rev="600000"/></a:lightRig></a:scene3d><a:sp3d extrusionH="228600" contourW="12700"/>"#,
    )
    .expect("a scene");
    assert_eq!(got.scene.camera, a::PresetCameraType::PerspectiveLeft);
    assert_eq!(got.scene.fov, Some(90.0));
    assert_eq!(
        got.scene.rotation,
        Some(Rotation {
            lat: 20.0,
            lon: 330.0,
            rev: 0.0
        })
    );
    assert_eq!(got.scene.direction, a::LightRigDirection::Br);
    assert_eq!(
        got.scene.rig_rotation,
        Some(Rotation {
            lat: 0.0,
            lon: 0.0,
            rev: 10.0
        })
    );
    assert_eq!(got.shape.extrusion, 24.0);
    assert!((got.shape.contour_width - 4.0 / 3.0).abs() < 1e-12);
}
