//! Model files that state more than they hold, held to the bounds of the reader and of a
//! page's work.

use std::cell::Cell;
use std::sync::Arc;

use super::asset::{Asset, AssetError};
use super::budget::{self, PAGE};
use super::math::{M4, V3};
use super::pose;
use super::scene::Projection;
use super::tests::{OBJECT_4IN, ambient_scene, layout_of, png};
use super::{Drawn, MODEL_TOO_LARGE, cache, read, render};
use crate::page_work::PageWork;
use crate::test_support::glb::glb;

/// The accessors and buffer views every model here begins with: 0 is three positions of a
/// triangle over the whole view, 1 its indices.
const ACCESSORS: &str = r#"{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-9,-9,0],"max":[9,9,0]},
{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}"#;
const VIEWS: &str =
    r#"{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}"#;

/// The bytes those read, 44 of them.
fn bin() -> Vec<u8> {
    let mut bin = Vec::new();
    for v in [-9.0f32, -9.0, 0.0, 9.0, -9.0, 0.0, 0.0, 9.0, 0.0] {
        bin.extend(v.to_le_bytes());
    }
    for i in [0u16, 1, 2, 0] {
        bin.extend(i.to_le_bytes());
    }
    bin
}

/// What a model states besides its first accessors and views.
#[derive(Default)]
struct Stated<'a> {
    accessors: &'a str,
    views: &'a str,
    primitives: &'a str,
    nodes: &'a str,
    /// Further members of the document, each with a comma before it.
    rest: &'a str,
    bin: Vec<u8>,
}

/// The file of a model stating `s`, one node drawing its one mesh unless it states others.
fn model(s: &Stated<'_>) -> Vec<u8> {
    let nodes = if s.nodes.is_empty() {
        r#"{"mesh":0}"#
    } else {
        s.nodes
    };
    let mut data = bin();
    data.extend(&s.bin);
    glb(
        &format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{nodes}],
"meshes":[{{"primitives":[{}]}}],"accessors":[{ACCESSORS}{}],"bufferViews":[{VIEWS}{}],
"buffers":[{{"byteLength":{}}}]{}}}"#,
            s.primitives,
            s.accessors,
            s.views,
            data.len(),
            s.rest
        ),
        &data,
    )
}

const TRIANGLE: &str = r#"{"attributes":{"POSITION":0},"indices":1}"#;

#[test]
fn a_reference_the_library_does_not_check_is_checked_before_it() {
    let missing = Asset::read(&model(&Stated {
        primitives: r#"{"attributes":{"POSITION":7}}"#,
        ..Stated::default()
    }));
    assert!(
        matches!(missing, Err(AssetError::Malformed(_))),
        "{missing:?}"
    );
    // The channel of a node that is not there and the one of a part no node has move nothing;
    // the third moves the node.
    let asset = Asset::read(&model(&Stated {
        primitives: TRIANGLE,
        accessors: r#",{"bufferView":2,"componentType":5126,"count":1,"type":"SCALAR"},
{"bufferView":0,"componentType":5126,"count":1,"type":"VEC3"}"#,
        views: r#",{"buffer":0,"byteOffset":0,"byteLength":4}"#,
        rest: r#","animations":[{"samplers":[{"input":2,"output":3}],"channels":[
{"sampler":0,"target":{"node":5,"path":"translation"}},
{"sampler":0,"target":{"node":0,"path":"colour"}},
{"sampler":0,"target":{"node":0,"path":"translation"}}]}]"#,
        ..Stated::default()
    }))
    .expect("reads");
    assert_eq!(asset.animations[0].channels.len(), 1);
}

#[test]
fn an_accessor_of_another_type_than_it_is_read_as_reads_as_none() {
    // Signed bytes as colours and texture coordinates, floats as indices and joints, and
    // unsigned words as rotations: types those are never of.
    let asset = Asset::read(&model(&Stated {
        accessors: r#",{"bufferView":0,"componentType":5120,"count":3,"type":"VEC4"},
{"bufferView":0,"componentType":5120,"count":3,"type":"VEC2"},
{"bufferView":0,"componentType":5126,"count":3,"type":"SCALAR"},
{"bufferView":3,"componentType":5126,"count":3,"type":"VEC4"},
{"bufferView":3,"componentType":5125,"count":3,"type":"VEC4"}"#,
        views: r#",{"buffer":0,"byteOffset":0,"byteLength":4},{"buffer":0,"byteOffset":44,"byteLength":48}"#,
        primitives: r#"{"attributes":{"POSITION":0,"COLOR_0":2,"TEXCOORD_0":3,"JOINTS_0":5,"WEIGHTS_0":2},"indices":4}"#,
        rest: r#","animations":[{"samplers":[{"input":4,"output":6}],"channels":[
{"sampler":0,"target":{"node":0,"path":"rotation"}}]}]"#,
        bin: vec![0; 48],
        ..Stated::default()
    }))
    .expect("reads");
    let prim = &asset.meshes[0][0];
    assert!(prim.colours.is_none() && prim.uvs[0].is_none());
    assert!(prim.joints.is_none() && prim.weights.is_none());
    // Without indices the vertices are drawn in turn.
    assert_eq!(prim.triangles, [[0, 1, 2]]);
    assert!(asset.animations[0].channels.is_empty());
}

#[test]
fn an_image_that_states_no_type_or_no_bytes_does_not_end_the_reading() {
    let picture = png(90);
    let len = picture.len();
    let asset = Asset::read(&model(&Stated {
        primitives: TRIANGLE,
        views: &format!(r#",{{"buffer":0,"byteOffset":44,"byteLength":{len}}}"#),
        rest: r#","images":[{"bufferView":2},{},{"bufferView":2,"mimeType":"image/png"}],
"textures":[{"source":0},{"source":1},{"source":2}]"#,
        bin: picture,
        ..Stated::default()
    }))
    .expect("reads");
    let [Some(first), None, Some(third)] = &asset.textures[..] else {
        panic!("{:?}", asset.textures);
    };
    // Two images of one buffer view are one picture.
    assert!(Arc::ptr_eq(&first.rgba, &third.rgba));
}

#[test]
fn a_document_is_weighed_before_it_is_read() {
    // Two megabytes of empty nodes, each of which takes hundreds of bytes once read.
    let nodes = vec!["{}"; 700_000].join(",");
    let read = Asset::read(&model(&Stated {
        primitives: TRIANGLE,
        nodes: &nodes,
        ..Stated::default()
    }));
    assert!(matches!(read, Err(AssetError::TooLarge(_))), "{read:?}");
}

/// A sparse accessor of `count` elements of `kind` and `component` that holds one value, its
/// first, of the bytes at the start of the file.
fn sparse(count: usize, component: u32, kind: &str) -> String {
    format!(
        r#",{{"componentType":{component},"count":{count},"type":"{kind}","min":[0,0,0],"max":[1,1,1],
"sparse":{{"count":1,"indices":{{"bufferView":1,"componentType":5123}},"values":{{"bufferView":0}}}}}}"#
    )
}

/// A view of the first positions whose elements are `stride` bytes apart.
fn strided(stride: usize) -> String {
    format!(r#",{{"buffer":0,"byteOffset":0,"byteLength":36,"byteStride":{stride}}}"#)
}

#[test]
fn elements_closer_together_than_they_are_long_are_refused() {
    // Vectors of twelve bytes four apart: as an accessor's own elements, and as the values of a
    // sparse one.
    let own = r#",{"bufferView":2,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}"#;
    let values = r#",{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,1],
"sparse":{"count":2,"indices":{"bufferView":1,"componentType":5123},"values":{"bufferView":2}}}"#;
    for accessor in [own, values] {
        let read = |stride: usize| {
            Asset::read(&model(&Stated {
                accessors: accessor,
                views: &strided(stride),
                primitives: r#"{"attributes":{"POSITION":2},"indices":1}"#,
                ..Stated::default()
            }))
        };
        assert!(read(12).is_ok());
        let close = read(4);
        assert!(matches!(close, Err(AssetError::Malformed(_))), "{close:?}");
    }
}

/// Two indices four bytes apart take six bytes, not the four of two side by side.
#[test]
fn the_indices_of_a_sparse_accessor_end_where_their_stride_puts_them() {
    let read = |length: usize| {
        Asset::read(&model(&Stated {
            accessors: r#",{"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,1,1],
"sparse":{"count":2,"indices":{"bufferView":2,"componentType":5123},"values":{"bufferView":0}}}"#,
            views: &format!(
                r#",{{"buffer":0,"byteOffset":44,"byteLength":{length},"byteStride":4}}"#
            ),
            primitives: r#"{"attributes":{"POSITION":2},"indices":1}"#,
            bin: vec![1, 0, 0xFF, 0xFF, 3, 0, 0, 0],
            ..Stated::default()
        }))
    };
    let asset = read(6).expect("reads");
    let positions = &asset.meshes[0][0].positions;
    assert_eq!(positions[0], V3::ZERO);
    assert_eq!(positions[1], V3::new(-9.0, -9.0, 0.0));
    assert_eq!(positions[2], V3::ZERO);
    assert_eq!(positions[3], V3::new(9.0, -9.0, 0.0));
    let short = read(4);
    assert!(matches!(short, Err(AssetError::Malformed(_))), "{short:?}");
}

#[test]
fn an_accessor_named_many_times_is_read_once() {
    // Two hundred primitives of one million vertices, the same ones.
    let primitives = vec![r#"{"attributes":{"POSITION":2,"NORMAL":2},"indices":1}"#; 200];
    let asset = Asset::read(&model(&Stated {
        accessors: &sparse(1_000_000, 5126, "VEC3"),
        primitives: &primitives.join(","),
        ..Stated::default()
    }))
    .expect("reads");
    let first = &asset.meshes[0][0].positions;
    for prim in &asset.meshes[0] {
        assert!(Arc::ptr_eq(first, &prim.positions));
        assert!(Arc::ptr_eq(first, prim.normals.as_ref().expect("normals")));
    }
    assert!(asset.bytes < 30 << 20, "{}", asset.bytes);
}

#[test]
fn triangles_made_of_one_list_of_indices_count_each_time() {
    // A strip of three million indices, whose triangles take twelve bytes each.
    let strip = r#"{"attributes":{"POSITION":0},"indices":2,"mode":5}"#;
    let read = |primitives: usize| {
        Asset::read(&model(&Stated {
            accessors: &sparse(3_000_000, 5125, "SCALAR"),
            primitives: &vec![strip; primitives].join(","),
            ..Stated::default()
        }))
    };
    assert!(read(2).is_ok());
    let many = read(20);
    assert!(matches!(many, Err(AssetError::TooLarge(_))), "{many:?}");
}

#[test]
fn nodes_share_the_weights_of_their_mesh() {
    let targets = ["{}"; 3].join(",");
    let primitive =
        format!(r#"{{"attributes":{{"POSITION":0}},"targets":[{targets}]}}],"weights":[1,2,3"#);
    let asset = Asset::read(&model(&Stated {
        primitives: &primitive,
        nodes: r#"{"mesh":0},{"mesh":0}"#,
        ..Stated::default()
    }))
    .expect("reads");
    assert_eq!(asset.nodes[0].weights[..], [1.0, 2.0, 3.0]);
    assert!(Arc::ptr_eq(
        &asset.nodes[0].weights,
        &asset.nodes[1].weights
    ));
}

#[test]
fn the_offsets_of_morph_targets_are_bounded_with_the_vertices_they_move() {
    let read = |targets: usize| {
        let primitive = format!(
            r#"{{"attributes":{{"POSITION":2}},"targets":[{}]}}"#,
            vec!["{}"; targets].join(",")
        );
        Asset::read(&model(&Stated {
            accessors: &sparse(300_000, 5126, "VEC3"),
            primitives: &primitive,
            ..Stated::default()
        }))
        .expect("reads")
    };
    let few = pose::posing(&read(100)).expect("within the bounds");
    assert_eq!(few.morph_offsets, 30_000_000);
    assert_eq!(pose::posing(&read(1_000)), None);
}

/// The cache keeps four models: a page of five takes the reading of each every time it shows
/// it, also of one that is never posed.
#[test]
fn a_model_that_is_refused_takes_what_reading_it_took() {
    let primitive = format!(
        r#"{{"attributes":{{"POSITION":2}},"targets":[{}]}}"#,
        vec!["{}"; 1_000].join(",")
    );
    let bytes = model(&Stated {
        accessors: &sparse(300_000, 5126, "VEC3"),
        primitives: &primitive,
        ..Stated::default()
    });
    let mut left = PageWork::new(PAGE);
    let asset = read(&bytes, &mut left).expect("the page holds it");
    assert_eq!(pose::posing(&asset), None);
    let once = PAGE - left.left();
    assert_eq!(
        once,
        budget::looking_up(bytes.len()) + budget::reading(asset.bytes, asset.read_pixels)
    );
    assert!(once > 300_000 * 24 / 16);
    read(&bytes, &mut left).expect("the page holds it again");
    assert_eq!(PAGE - left.left(), 2 * once);
    let mut little = PageWork::new(once - 1);
    assert_eq!(read(&bytes, &mut little).err(), Some(MODEL_TOO_LARGE));
    assert_eq!(little.left(), 0);
}

#[test]
fn a_model_that_covers_its_picture_too_often_is_not_drawn() {
    // One triangle over the whole picture, drawn 400,000 times.
    let many = |primitives: usize| {
        let mut bin = Vec::new();
        for _ in 0..1_000 {
            for i in [0u16, 1, 2] {
                bin.extend(i.to_le_bytes());
            }
        }
        Asset::read(&model(&Stated {
            accessors: r#",{"bufferView":2,"componentType":5123,"count":3000,"type":"SCALAR"}"#,
            views: r#",{"buffer":0,"byteOffset":44,"byteLength":6000}"#,
            primitives: &vec![r#"{"attributes":{"POSITION":0},"indices":2}"#; primitives].join(","),
            bin,
            ..Stated::default()
        }))
        .expect("reads")
    };
    let scene = ambient_scene(Projection::Orthographic { size: 1.0 }, 1.6, OBJECT_4IN);
    let layout = layout_of(OBJECT_4IN, 4.0, 4.0);
    let asset = many(400);
    assert!(
        pose::posing(&asset).is_some(),
        "posing it is within the bounds"
    );
    let drawn = render(&asset, &scene, None, &layout, PageWork::new(PAGE)).expect("no error");
    assert!(drawn.image.is_none());
    assert!(drawn.units > 1_000_000 * 1_000_000 / 2, "{}", drawn.units);
}

#[test]
fn the_models_of_a_page_share_one_amount_of_work() {
    let mut left = PageWork::new(PAGE);
    assert!(left.holds(PAGE));
    assert!(left.take(PAGE / 2) && left.take(PAGE / 4));
    assert!(!left.holds(PAGE / 2), "a quarter is left");
    assert!(left.holds(PAGE / 4));
    assert!(!left.take(PAGE / 2), "more than is left takes all of it");
    assert!(!left.holds(1));
    // Even looking a model up takes some, so that a page of empty files ends too.
    assert!(!left.take(budget::looking_up(0)));
}

#[test]
fn a_model_refused_for_its_work_is_drawn_again_only_where_more_is_left() {
    let scene = ambient_scene(Projection::Orthographic { size: 1.0 }, 1.6, OBJECT_4IN);
    let layout = layout_of(OBJECT_4IN, 4.0, 4.0);
    let draws = Cell::new(0);
    let picture = |left: PageWork| {
        // The key is this test's own.
        let key = b"a model refused for its work";
        cache::picture(key, &scene, None, &layout, left, || {
            draws.set(draws.get() + 1);
            Ok(Drawn {
                image: None,
                units: 1 << 20,
            })
        })
        .expect("no error")
    };
    let mut little = PageWork::new(PAGE);
    little.take(PAGE - 1_000);
    picture(little);
    picture(little);
    assert_eq!(draws.get(), 1, "the outcome is kept");
    picture(PageWork::new(PAGE));
    assert_eq!(draws.get(), 2);
}

#[test]
fn a_skin_places_its_joints_once_for_all_the_nodes_that_wear_it() {
    // Two nodes of one skin whose only joint is node 2, moved one to the right.
    let asset = Asset::read(&model(&Stated {
        accessors: r#",{"bufferView":2,"componentType":5121,"count":3,"type":"VEC4"},
{"bufferView":3,"componentType":5126,"count":3,"type":"VEC4"}"#,
        views: r#",{"buffer":0,"byteOffset":44,"byteLength":12},{"buffer":0,"byteOffset":56,"byteLength":48}"#,
        primitives: r#"{"attributes":{"POSITION":0,"JOINTS_0":2,"WEIGHTS_0":3},"indices":1}"#,
        nodes: r#"{"mesh":0,"skin":0,"children":[1,2]},{"mesh":0,"skin":0},{"translation":[1,0,0]}"#,
        rest: r#","skins":[{"joints":[2]}]"#,
        bin: {
            let mut bin = vec![0u8; 12];
            for _ in 0..3 {
                for w in [1.0f32, 0.0, 0.0, 0.0] {
                    bin.extend(w.to_le_bytes());
                }
            }
            bin
        },
    }))
    .expect("reads");
    let posed = pose::pose(&asset, None, &M4::IDENTITY);
    assert_eq!(posed.len(), 2);
    for one in &posed {
        let moved = one.vertices[0].pos - V3::new(-8.0, -9.0, 0.0);
        assert!(moved.length() < 1e-9, "{:?}", one.vertices[0].pos);
    }
    // One joint for the two nodes; the matrix that would undo it is stated nowhere and kept
    // nowhere.
    assert!(asset.skins[0].inverse_binds.is_none());
    assert_eq!(pose::posing(&asset).expect("within the bounds").joints, 1);
}

/// Each skin states its joints in two characters each and places them all once worn.
#[test]
fn the_joints_of_a_models_skins_are_bounded_together() {
    let read = |skins: usize| {
        let skin = format!(r#"{{"joints":[{}]}}"#, vec!["0"; 300_000].join(","));
        let nodes: Vec<String> = (0..skins)
            .map(|n| format!(r#"{{"mesh":0,"skin":{n}}}"#))
            .collect();
        let children: Vec<String> = (1..=skins).map(|n| n.to_string()).collect();
        Asset::read(&model(&Stated {
            primitives: TRIANGLE,
            nodes: &format!(
                r#"{{"children":[{}]}},{}"#,
                children.join(","),
                nodes.join(",")
            ),
            rest: &format!(r#","skins":[{}]"#, vec![skin; skins].join(",")),
            ..Stated::default()
        }))
        .expect("reads")
    };
    let few = pose::posing(&read(3)).expect("within the bounds");
    assert_eq!(few.joints, 900_000);
    assert_eq!(pose::posing(&read(4)), None);
}

/// A node that names itself and the others again and again is walked through once.
#[test]
fn a_child_named_many_times_stands_in_the_scene_once() {
    let asset = Asset::read(&model(&Stated {
        primitives: TRIANGLE,
        nodes: &format!(
            r#"{{"translation":[1,0,0],"children":[{}]}},{{"mesh":0,"children":[0,1]}}"#,
            vec!["1"; 500_000].join(",")
        ),
        ..Stated::default()
    }))
    .expect("reads");
    let posed = pose::pose(&asset, None, &M4::IDENTITY);
    assert_eq!(posed.len(), 1);
    assert_eq!(posed[0].vertices[0].pos, V3::new(-8.0, -9.0, 0.0));
}
