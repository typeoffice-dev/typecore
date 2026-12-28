//! A glTF 2.0 model read into what the renderer poses and draws: its node tree, its meshes as
//! triangle lists, its materials with their pictures decoded, its skins and its animations.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

// glTF's Animation, Material, Primitive and AlphaMode share their names with this module's own
// types, so those stay written as `gltf::...`.
use gltf::animation::{Interpolation as GltfInterpolation, Property};
use gltf::mesh::Mode;
use gltf::scene::Transform;
use gltf::{Accessor, Semantic};
use typecore_image::MAX_READ_PIXELS;

use super::file::{File, NUMBER_BYTES, Numbers};
use super::math::{M4, Quat, V3};
use super::textures::{Images, MAX_DECODED_PIXELS, Texture};

/// Why a model cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AssetError {
    /// The bytes are not a glTF document the reader accepts.
    Document(String),
    /// A buffer lives outside the file (a URI that is not a `data:` URI).
    ExternalBuffer,
    /// The model's accessors state more elements than a model may hold
    /// ([`MAX_ELEMENTS`](super::file::MAX_ELEMENTS)).
    TooManyElements(usize),
    /// A part of the model takes more memory than one model may.
    TooLarge(&'static str),
    /// An accessor reaches past the data behind it.
    Malformed(&'static str),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(why) => write!(f, "the glTF model cannot be read: {why}"),
            Self::ExternalBuffer => f.write_str("the glTF model reads a buffer outside its file"),
            Self::TooManyElements(n) => write!(f, "the glTF model states {n} elements"),
            Self::TooLarge(what) => {
                write!(
                    f,
                    "the glTF model is too large: {what} would take more than a model may"
                )
            }
            Self::Malformed(why) => write!(f, "the glTF model is malformed: {why}"),
        }
    }
}

/// A texture a material reads and the UV set it reads it through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TexRef {
    pub texture: usize,
    pub set: u32,
    /// A normal map's scale or an occlusion map's strength; 1 otherwise.
    pub amount: f64,
}

/// How a material's alpha is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AlphaMode {
    Opaque,
    Mask(f64),
    Blend,
}

/// A glTF metallic-roughness material.
#[derive(Clone, Debug)]
pub(crate) struct Material {
    /// Linear RGBA.
    pub base: [f64; 4],
    pub base_texture: Option<TexRef>,
    pub metallic: f64,
    pub roughness: f64,
    pub metal_rough_texture: Option<TexRef>,
    pub normal_texture: Option<TexRef>,
    pub occlusion_texture: Option<TexRef>,
    pub emissive: V3,
    pub emissive_texture: Option<TexRef>,
    pub alpha: AlphaMode,
    pub double_sided: bool,
}

impl Default for Material {
    /// glTF's default material: white, fully metallic, fully rough.
    fn default() -> Self {
        Self {
            base: [1.0; 4],
            base_texture: None,
            metallic: 1.0,
            roughness: 1.0,
            metal_rough_texture: None,
            normal_texture: None,
            occlusion_texture: None,
            emissive: V3::ZERO,
            emissive_texture: None,
            alpha: AlphaMode::Opaque,
            double_sided: false,
        }
    }
}

/// The offsets one morph target moves a primitive's vertices by.
#[derive(Clone, Debug, Default)]
pub(crate) struct MorphTarget {
    pub positions: Arc<[V3]>,
    pub normals: Arc<[V3]>,
}

/// One drawable part of a mesh, as a triangle list. What it reads of an accessor it shares
/// with the others that read it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Primitive {
    pub positions: Arc<[V3]>,
    pub normals: Option<Arc<[V3]>>,
    pub uvs: [Option<Arc<[[f64; 2]]>>; 2],
    /// Linear RGBA.
    pub colours: Option<Arc<[[f64; 4]]>>,
    pub joints: Option<Arc<[[u16; 4]]>>,
    pub weights: Option<Arc<[[f64; 4]]>>,
    pub targets: Vec<MorphTarget>,
    /// Three vertex indices per triangle.
    pub triangles: Vec<[u32; 3]>,
    pub material: Option<usize>,
}

/// A node's own placement in its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Local {
    Matrix(M4),
    Trs { t: V3, r: Quat, s: V3 },
}

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub local: Local,
    pub mesh: Option<usize>,
    pub skin: Option<usize>,
    pub children: Vec<usize>,
    /// The morph weights the node states, else its mesh's.
    pub weights: Arc<[f64]>,
}

#[derive(Clone, Debug)]
pub(crate) struct Skin {
    pub joints: Vec<usize>,
    /// The matrix that undoes each joint, the identity for one past those stated.
    pub inverse_binds: Option<Arc<[M4]>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Interpolation {
    Step,
    Linear,
    Cubic,
}

/// What one animation channel moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Path {
    Translation,
    Rotation,
    Scale,
    Weights,
}

#[derive(Clone, Debug)]
pub(crate) struct Channel {
    pub node: usize,
    pub path: Path,
    pub interpolation: Interpolation,
    pub times: Arc<[f64]>,
    /// The output values, flattened: per key `width` values, three times as many for a cubic
    /// spline (in-tangent, value, out-tangent).
    pub values: Arc<[f64]>,
    pub width: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Animation {
    /// One for each part of a node it moves.
    pub channels: Vec<Channel>,
    /// The last key time of every channel.
    pub duration: f64,
}

/// A glTF model, read.
#[derive(Clone, Debug, Default)]
pub(crate) struct Asset {
    pub nodes: Vec<Node>,
    /// The nodes of the scene drawn: the document's scene, else its first.
    pub roots: Vec<usize>,
    pub meshes: Vec<Vec<Primitive>>,
    pub materials: Vec<Material>,
    pub textures: Vec<Option<Texture>>,
    pub skins: Vec<Skin>,
    pub animations: Vec<Animation>,
    /// The bytes the model takes, about.
    pub bytes: usize,
    /// The pixels its pictures' files state, all of which were read.
    pub read_pixels: u64,
}

impl Asset {
    /// The model in `bytes` (binary glTF, or glTF JSON whose buffers are `data:` URIs).
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, AssetError> {
        Self::read_within(bytes, MAX_DECODED_PIXELS)
    }

    /// The model in `bytes`, its images decoded within `pixel_budget` pixels together.
    pub(crate) fn read_within(bytes: &[u8], pixel_budget: u64) -> Result<Self, AssetError> {
        let file = File::open(bytes)?;
        let gltf = &file.document;
        let mut numbers = Numbers::of(&file);

        let mut images = Images::of(&file, pixel_budget);
        let textures = gltf
            .textures()
            .map(|t| images.texture(&t))
            .collect::<Vec<_>>();
        let materials = gltf.materials().map(|m| material(&m)).collect();

        let meshes = gltf
            .meshes()
            .map(|mesh| {
                mesh.primitives()
                    .filter_map(|prim| primitive(&prim, &mut numbers).transpose())
                    .collect()
            })
            .collect::<Result<Vec<Vec<Primitive>>, _>>()?;

        let widened = |w: &[f32]| w.iter().map(|v| f64::from(*v)).collect::<Arc<[f64]>>();
        let mesh_weights: Vec<Arc<[f64]>> = gltf
            .meshes()
            .map(|m| m.weights().map(widened).unwrap_or_default())
            .collect();
        let nodes = gltf
            .nodes()
            .map(|n| {
                let local = match n.transform() {
                    Transform::Matrix { matrix } => Local::Matrix(M4::of_columns(matrix)),
                    Transform::Decomposed {
                        translation,
                        rotation,
                        scale,
                    } => Local::Trs {
                        t: V3::of(translation),
                        r: Quat::of(rotation),
                        s: V3::of(scale),
                    },
                };
                let mesh = n.mesh().map(|m| m.index());
                let weights = n
                    .weights()
                    .map(widened)
                    .or_else(|| mesh_weights.get(mesh?).cloned())
                    .unwrap_or_default();
                Node {
                    local,
                    mesh,
                    skin: n.skin().map(|s| s.index()),
                    children: n.children().map(|c| c.index()).collect(),
                    weights,
                }
            })
            .collect();

        let skins = gltf
            .skins()
            .map(|s| {
                let joints = s.joints();
                numbers.made::<usize>(joints.len())?;
                let inverse_binds = match s.inverse_bind_matrices() {
                    Some(a) => numbers.matrices(&a)?,
                    None => None,
                };
                Ok(Skin {
                    joints: joints.map(|j| j.index()).collect(),
                    inverse_binds,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let animations = gltf
            .animations()
            .map(|a| animation(&a, &mut numbers))
            .collect::<Result<Vec<_>, _>>()?;

        let roots = gltf
            .default_scene()
            .or_else(|| gltf.scenes().next())
            .map(|s| s.nodes().map(|n| n.index()).collect())
            .unwrap_or_default();

        let held = usize::try_from((pixel_budget - images.held_left).saturating_mul(4));
        Ok(Self {
            nodes,
            roots,
            meshes,
            materials,
            textures,
            skins,
            animations,
            bytes: (NUMBER_BYTES - numbers.left())
                .saturating_add(file.json_bytes)
                .saturating_add(held.unwrap_or(usize::MAX)),
            read_pixels: MAX_READ_PIXELS - images.read_left,
        })
    }
}

fn tex_ref(texture: usize, set: u32, amount: f64) -> TexRef {
    TexRef {
        texture,
        set,
        amount,
    }
}

fn material(m: &gltf::Material<'_>) -> Material {
    let pbr = m.pbr_metallic_roughness();
    let f = pbr.base_color_factor();
    Material {
        base: [f[0], f[1], f[2], f[3]].map(f64::from),
        base_texture: pbr
            .base_color_texture()
            .map(|i| tex_ref(i.texture().index(), i.tex_coord(), 1.0)),
        metallic: f64::from(pbr.metallic_factor()),
        roughness: f64::from(pbr.roughness_factor()),
        metal_rough_texture: pbr
            .metallic_roughness_texture()
            .map(|i| tex_ref(i.texture().index(), i.tex_coord(), 1.0)),
        normal_texture: m
            .normal_texture()
            .map(|n| tex_ref(n.texture().index(), n.tex_coord(), f64::from(n.scale()))),
        occlusion_texture: m
            .occlusion_texture()
            .map(|o| tex_ref(o.texture().index(), o.tex_coord(), f64::from(o.strength()))),
        emissive: V3::of(m.emissive_factor()),
        emissive_texture: m
            .emissive_texture()
            .map(|i| tex_ref(i.texture().index(), i.tex_coord(), 1.0)),
        alpha: match m.alpha_mode() {
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => {
                AlphaMode::Mask(f64::from(m.alpha_cutoff().unwrap_or(0.5)))
            }
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
        },
        double_sided: m.double_sided(),
    }
}

/// What `read` gives for the accessor `a`, where it holds one item for each of `n` vertices.
fn each<'a, T>(
    a: Option<Accessor<'a>>,
    n: usize,
    mut read: impl FnMut(&Accessor<'a>) -> Result<Option<Arc<[T]>>, AssetError>,
) -> Result<Option<Arc<[T]>>, AssetError> {
    match a {
        Some(a) => Ok(read(&a)?.filter(|items| items.len() == n)),
        None => Ok(None),
    }
}

/// A primitive's vertices and triangles; `None` for points and lines, which a model's picture
/// does not show, and for a primitive with no positions.
fn primitive(
    prim: &gltf::Primitive<'_>,
    numbers: &mut Numbers<'_>,
) -> Result<Option<Primitive>, AssetError> {
    let mode = prim.mode();
    if matches!(
        mode,
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip
    ) {
        return Ok(None);
    }
    let positions = match prim.get(&Semantic::Positions) {
        Some(a) => numbers.vectors(&a)?,
        None => None,
    };
    let Some(positions) = positions else {
        return Ok(None);
    };
    let n = positions.len();
    let listed = match prim.indices() {
        Some(a) => numbers.indices(&a)?,
        None => None,
    };
    let indices = match listed {
        Some(listed) => listed,
        None => match u32::try_from(n) {
            Ok(n) => (0..n).collect(),
            Err(_) => return Ok(None),
        },
    };
    numbers.made::<[u32; 3]>(match mode {
        Mode::Triangles => indices.len() / 3,
        _ => indices.len(),
    })?;
    let within = |t: &[u32; 3]| t.iter().all(|&i| (i as usize) < n);
    let triangles: Vec<[u32; 3]> = match mode {
        Mode::TriangleStrip => indices
            .windows(3)
            .enumerate()
            .map(|(k, w)| {
                if k % 2 == 0 {
                    [w[0], w[1], w[2]]
                } else {
                    [w[1], w[0], w[2]]
                }
            })
            .filter(within)
            .collect(),
        Mode::TriangleFan => indices
            .get(1..)
            .unwrap_or_default()
            .windows(2)
            .map(|w| [indices[0], w[0], w[1]])
            .filter(within)
            .collect(),
        _ => indices
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .filter(within)
            .collect(),
    };
    let attribute = |of: Semantic| prim.get(&of);
    let normals = each(attribute(Semantic::Normals), n, |a| numbers.vectors(a))?;
    let uvs = [
        each(attribute(Semantic::TexCoords(0)), n, |a| numbers.pairs(a))?,
        each(attribute(Semantic::TexCoords(1)), n, |a| numbers.pairs(a))?,
    ];
    let colours = each(attribute(Semantic::Colors(0)), n, |a| numbers.colours(a))?;
    let joints = each(attribute(Semantic::Joints(0)), n, |a| numbers.joints(a))?;
    let weights = each(attribute(Semantic::Weights(0)), n, |a| numbers.weights(a))?;
    let targets = prim
        .morph_targets()
        .map(|t| {
            Ok(MorphTarget {
                positions: each(t.positions(), n, |a| numbers.vectors(a))?.unwrap_or_default(),
                normals: each(t.normals(), n, |a| numbers.vectors(a))?.unwrap_or_default(),
            })
        })
        .collect::<Result<Vec<_>, AssetError>>()?;
    Ok(Some(Primitive {
        positions,
        normals,
        uvs,
        colours,
        joints,
        weights,
        targets,
        triangles,
        material: prim.material().index(),
    }))
}

/// An animation's channels, the last where several move the same part of a node.
fn animation(a: &gltf::Animation<'_>, numbers: &mut Numbers<'_>) -> Result<Animation, AssetError> {
    let mut channels: Vec<Channel> = Vec::new();
    let mut moved: HashMap<(usize, Path), usize> = HashMap::new();
    let mut duration = 0.0f64;
    for ch in a.channels() {
        let sampler = ch.sampler();
        let path = match ch.target().property() {
            Property::Translation => Path::Translation,
            Property::Rotation => Path::Rotation,
            Property::Scale => Path::Scale,
            Property::MorphTargetWeights => Path::Weights,
        };
        let Some(times) = numbers.times(&sampler.input())? else {
            continue;
        };
        let Some(values) = numbers.values(&sampler.output(), path)? else {
            continue;
        };
        let interpolation = match sampler.interpolation() {
            GltfInterpolation::Step => Interpolation::Step,
            GltfInterpolation::Linear => Interpolation::Linear,
            GltfInterpolation::CubicSpline => Interpolation::Cubic,
        };
        let points = if interpolation == Interpolation::Cubic {
            3
        } else {
            1
        };
        let width = match path {
            Path::Translation | Path::Scale => 3,
            Path::Rotation => 4,
            Path::Weights => values.len() / times.len().max(1) / points,
        };
        if width == 0 || times.is_empty() || values.len() / times.len() < points * width {
            continue;
        }
        duration = times.last().copied().unwrap_or(0.0).max(duration);
        let node = ch.target().node().index();
        let channel = Channel {
            node,
            path,
            interpolation,
            times,
            values,
            width,
        };
        match moved.get(&(node, path)) {
            Some(&at) => channels[at] = channel,
            None => {
                moved.insert((node, path), channels.len());
                channels.push(channel);
            }
        }
    }
    Ok(Animation { channels, duration })
}
