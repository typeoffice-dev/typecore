//! The model renderer against PowerPoint 16.114's pictures of the `model3d` probes
//! (`testing/powerpoint-probes/model3d`, read from the 300 ppi images of its PDFs).

use std::sync::Arc;

use typecore_draw::ImageData;
use typecore_model::schema::am3d::Model3D;

use super::asset::Asset;
use super::budget::PAGE;
use super::math::V3;
use super::scene::{Camera, Light, Placement, Projection, Scene, Viewport};
use super::{Layout, render};
use crate::page_work::PageWork;
use crate::test_support::glb::{glb, glb_box};
use crate::transform::Frame;

/// A 4 inch square frame, as the probes place their models.
fn frame(w_in: f64, h_in: f64) -> Frame {
    Frame {
        x: 0.0,
        y: 0.0,
        w: w_in * 96.0,
        h: h_in * 96.0,
        rotation: 0.0,
        flip_h: false,
        flip_v: false,
    }
}

pub(super) fn ambient_scene(projection: Projection, camera_z: f64, viewport: Viewport) -> Scene {
    Scene {
        camera: Camera {
            pos: V3::new(0.0, 0.0, camera_z),
            look_at: V3::ZERO,
            up: V3::new(0.0, 1.0, 0.0),
            projection,
        },
        placement: Placement {
            metres_per_unit: 1.0,
            pre: V3::ZERO,
            scale: V3::new(1.0, 1.0, 1.0),
            turn: V3::ZERO,
            post: V3::ZERO,
        },
        viewport,
        ambient: V3::new(1.0, 1.0, 1.0),
        lights: Vec::<Light>::new(),
    }
}

fn layout_maybe(viewport: Viewport, w_in: f64, h_in: f64) -> Option<Layout> {
    let model = Model3D::default();
    Layout::of(&viewport, &model, &frame(w_in, h_in))
}

pub(super) fn layout_of(viewport: Viewport, w_in: f64, h_in: f64) -> Layout {
    layout_maybe(viewport, w_in, h_in).expect("a layout")
}

/// The covered box of a picture: `x0, x1, y0, y1`, ends exclusive.
fn covered(img: &ImageData) -> (u32, u32, u32, u32) {
    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..img.height {
        for x in 0..img.width {
            if img.bytes[((y * img.width + x) * 4 + 3) as usize] > 0 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x0, x1, y0, y1)
}

fn pixel(img: &ImageData, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * img.width + x) * 4) as usize;
    [
        img.bytes[at],
        img.bytes[at + 1],
        img.bytes[at + 2],
        img.bytes[at + 3],
    ]
}

/// `asset` drawn at rest.
fn drawn(asset: &Asset, scene: &Scene, layout: &Layout) -> ImageData {
    let drawn = render(asset, scene, None, layout, PageWork::new(PAGE)).expect("drawn");
    drawn.image.expect("a picture")
}

pub(super) const OBJECT_4IN: Viewport = Viewport::Object { size: 3_657_600 };

#[test]
fn an_object_viewport_picture_is_its_square_grown_by_nine_and_eight_pixels() {
    // PowerPoint's PDF: a 4 inch viewport on a 4 inch frame at (3, 1.75) in is a 1217 pixel
    // image of 292.08 pt at (213.84, 124.08) pt, the frame at (216, 126).
    let l = layout_of(OBJECT_4IN, 4.0, 4.0);
    assert_eq!((l.width, l.height), (1217, 1217));
    assert!(
        (l.dest.x - (213.84 - 216.0) * 96.0 / 72.0).abs() < 1e-9,
        "{:?}",
        l.dest
    );
    assert!(
        (l.dest.width - 292.08 * 96.0 / 72.0).abs() < 1e-9,
        "{:?}",
        l.dest
    );
    let half = layout_of(Viewport::Object { size: 1_828_800 }, 4.0, 4.0);
    assert_eq!(half.width, 617);
}

#[test]
fn a_window_viewport_picture_is_the_frame_and_the_scene_height_spans_it() {
    let l = layout_of(Viewport::Window, 6.0, 3.0);
    assert_eq!((l.width, l.height), (1800, 900));
    assert_eq!(l.span, 900.0);
    assert!((l.dest.width - 576.0).abs() < 1e-9 && (l.dest.height - 288.0).abs() < 1e-9);
}

#[test]
fn an_ambient_lit_panel_matches_powerpoint() {
    // `geo/o1`: a 0.5 m grey panel (base 0.5, roughness 0.5) facing an orthographic camera
    // spanning 1 m, white ambient light of illuminance 1. PowerPoint covered x 312..912 and
    // drew (246, 245, 244) inside.
    let asset = Asset::read(&glb_box([0.5, 0.5, 0.01], [0.5, 0.5, 0.5, 1.0], 0.5)).expect("model");
    let scene = ambient_scene(Projection::Orthographic { size: 1.0 }, 1.6, OBJECT_4IN);
    let layout = layout_of(OBJECT_4IN, 4.0, 4.0);
    let img = drawn(&asset, &scene, &layout);
    let (x0, x1, y0, y1) = covered(&img);
    assert_eq!((x0, x1, y0, y1), (312, 913, 312, 913));
    let c = pixel(&img, 612, 612);
    for (got, want) in c[..3].iter().zip([246u8, 245, 244]) {
        assert!(got.abs_diff(want) <= 2, "{c:?}");
    }
}

#[test]
fn a_perspective_camera_spans_its_field_of_view_across_the_viewport() {
    // `geo/p45`: the 0.5 m panel 1.595 m from a camera of 45 degrees covered 146 of the
    // viewport's 384 pixels at 96 dpi, 456 at 300.
    let asset = Asset::read(&glb_box([0.5, 0.5, 0.01], [0.5, 0.5, 0.5, 1.0], 0.5)).expect("model");
    let scene = ambient_scene(
        Projection::Perspective {
            fov: 45f64.to_radians(),
        },
        57_591_637.0 / 36_000_000.0,
        OBJECT_4IN,
    );
    let layout = layout_of(OBJECT_4IN, 4.0, 4.0);
    let img = drawn(&asset, &scene, &layout);
    let (x0, x1, _, _) = covered(&img);
    assert!((x1 - x0).abs_diff(456) <= 3, "{}", x1 - x0);
}

#[test]
fn a_viewport_too_large_to_draw_at_300_ppi_draws_within_the_pixel_budget() {
    // A document may state any viewport: at 300 ppi this one would need about 10^12 pixels.
    let l = layout_maybe(Viewport::Object { size: 914_400_000 }, 4.0, 4.0);
    let l = l.expect("a layout at a lower density");
    assert!(
        (l.width as u64) * (l.height as u64) <= super::PICTURE_PIXELS,
        "{l:?}"
    );
    assert!((l.width as u64) <= super::PICTURE_SIDE && (l.height as u64) <= super::PICTURE_SIDE);
    // The picture still covers the viewport's square (1000 in) in the frame.
    assert!(
        (l.dest.width - 1000.0 * 96.0).abs() / (1000.0 * 96.0) < 0.01,
        "{:?}",
        l.dest
    );
    let window = layout_of(Viewport::Window, 2000.0, 1.0);
    assert!((window.width as u64) <= super::PICTURE_SIDE, "{window:?}");
}

/// A mesh of `triangles` triangles (every index 0) drawn by `nodes` nodes.
fn instanced(triangles: usize, nodes: usize) -> Vec<u8> {
    let indices = triangles * 3;
    let mut bin = Vec::new();
    for v in [0.0f32, 0.0, 0.0] {
        bin.extend(v.to_le_bytes());
    }
    bin.resize(12 + indices * 2, 0);
    let node_list: Vec<String> = (0..nodes).map(|_| r#"{"mesh":0}"#.to_owned()).collect();
    let roots: Vec<String> = (0..nodes).map(|n| n.to_string()).collect();
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[{}]}}],"nodes":[{}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3","min":[0,0,0],"max":[0,0,0]}},
{{"bufferView":1,"componentType":5123,"count":{indices},"type":"SCALAR"}}],
"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":12}},{{"buffer":0,"byteOffset":12,"byteLength":{}}}],
"buffers":[{{"byteLength":{}}}]}}"#,
        roots.join(","),
        node_list.join(","),
        indices * 2,
        (12 + indices * 2).next_multiple_of(4)
    );
    glb(&json, &bin)
}

#[test]
fn a_mesh_drawn_by_many_nodes_counts_every_instance_against_the_budget() {
    // 100,000 triangles read once, drawn by 50 nodes: 5,000,000 triangles to draw.
    let many = Asset::read(&instanced(100_000, 50)).expect("the file reads");
    assert_eq!(super::pose::posing(&many), None);
    let few = Asset::read(&instanced(100_000, 2)).expect("the file reads");
    let few = super::pose::posing(&few).expect("within the bounds");
    assert_eq!((few.triangles, few.vertices), (200_000, 2));
}

#[test]
fn a_sparse_accessor_of_a_huge_count_is_refused_before_anything_is_read() {
    // 17 million positions stated by a sparse accessor holding one value, past the budget:
    // reading them would allocate 400 MB from a file of a few hundred bytes.
    let mut bin = Vec::new();
    bin.extend(0u16.to_le_bytes());
    bin.extend([0u8; 2]);
    for v in [1.0f32, 2.0, 3.0] {
        bin.extend(v.to_le_bytes());
    }
    let accessor = |count: u64, sparse: u64| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
"accessors":[{{"componentType":5126,"count":{count},"type":"VEC3","min":[0,0,0],"max":[1,2,3],
"sparse":{{"count":{sparse},"indices":{{"bufferView":0,"componentType":5123}},"values":{{"bufferView":1}}}}}}],
"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":2}},{{"buffer":0,"byteOffset":4,"byteLength":12}}],
"buffers":[{{"byteLength":16}}]}}"#
        )
    };
    let huge = Asset::read(&glb(&accessor(17_000_000, 1), &bin));
    assert!(
        matches!(huge, Err(super::asset::AssetError::TooManyElements(_))),
        "{huge:?}"
    );
    // A sparse part of more values than its data holds.
    let short = Asset::read(&glb(&accessor(10, 4), &bin));
    assert!(short.is_err(), "{short:?}");
    // The same accessor within the budget reads.
    assert!(Asset::read(&glb(&accessor(3, 1), &bin)).is_ok());
}

/// A 64 by 64 grey PNG, `shade` its level.
pub(super) fn png(shade: u8) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 64, 64);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("a header");
        w.write_image_data(&vec![shade; 64 * 64 * 3])
            .expect("pixels");
    }
    out
}

/// A model with `images` 64 by 64 pictures and `textures` textures naming them in turn.
fn textured(images: usize, textures: usize) -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
        bin.extend(v.to_le_bytes());
    }
    let mut views = vec![r#"{"buffer":0,"byteOffset":0,"byteLength":36}"#.to_owned()];
    let mut image_list = Vec::new();
    for i in 0..images {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let start = bin.len();
        let data = png(40 * i as u8);
        bin.extend(&data);
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{start},"byteLength":{}}}"#,
            data.len()
        ));
        image_list.push(format!(
            r#"{{"bufferView":{},"mimeType":"image/png"}}"#,
            i + 1
        ));
    }
    let texture_list: Vec<String> = (0..textures)
        .map(|t| format!(r#"{{"source":{}}}"#, t % images))
        .collect();
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}}],
"images":[{}],"textures":[{}],"bufferViews":[{}],"buffers":[{{"byteLength":{}}}]}}"#,
        image_list.join(","),
        texture_list.join(","),
        views.join(","),
        bin.len().next_multiple_of(4)
    );
    glb(&json, &bin)
}

#[test]
fn textures_naming_one_image_share_one_decode() {
    let asset = Asset::read(&textured(1, 4)).expect("reads");
    let first = asset.textures[0].as_ref().expect("decoded");
    for t in &asset.textures[1..] {
        let t = t.as_ref().expect("decoded");
        assert!(Arc::ptr_eq(&first.rgba, &t.rgba));
    }
}

#[test]
fn images_past_the_decoded_pixel_budget_are_drawn_without() {
    // Room for two 64 by 64 images: the third is left out, its textures drawing none.
    let asset = Asset::read_within(&textured(3, 6), 2 * 64 * 64).expect("reads");
    let drawn: Vec<bool> = asset.textures.iter().map(Option::is_some).collect();
    assert_eq!(drawn, [true, true, false, true, true, false]);
}
