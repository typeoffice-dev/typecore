//! A glTF 2.0 model read into what the renderer poses and draws: its node tree, its meshes as
//! triangle lists, its materials with their pictures decoded, its skins and its animations.

use std::fmt;
use std::sync::Arc;

use base64::Engine;
use gltf::accessor::sparse::IndexType;
use gltf::animation::util::ReadOutputs;
use gltf::animation::{Interpolation as GltfInterpolation, Property};
use gltf::buffer::{Source as BufferSource, View};
use gltf::image::Source as ImageSource;
use gltf::mesh::Mode;
use gltf::scene::Transform;
use gltf::texture::{MagFilter, WrappingMode};
// glTF's Animation, Material, Primitive, Texture and AlphaMode share their names with this
// module's own types, so those stay written as `gltf::...`.
use gltf::{Buffer, Gltf, Image};
use slideglance_draw::{ImageData, ImageFormat};

use super::math::{M4, Quat, V3};

/// The most elements (vertices, indices, morph offsets, animation keys, matrices) one model's
/// accessors may state together, checked before any is read, so a small file cannot ask for
/// an unbounded allocation (a sparse accessor of a huge count with no data behind it).
pub(crate) const MAX_ELEMENTS: usize = 16_000_000;

/// The most pixels one model's pictures hold once decoded, all images together; an image
/// past it is drawn without (its materials draw their factors alone).
pub(crate) const MAX_DECODED_PIXELS: u64 = 2 * 4096 * 4096;

/// Why a model cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AssetError {
    /// The bytes are not a glTF document the reader accepts.
    Document(String),
    /// A buffer lives outside the file (a URI that is not a `data:` URI).
    ExternalBuffer,
    /// The model's accessors state more than [`MAX_ELEMENTS`] elements.
    TooManyElements(usize),
    /// An accessor reaches past the data behind it.
    Malformed(&'static str),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(why) => write!(f, "the glTF model cannot be read: {why}"),
            Self::ExternalBuffer => f.write_str("the glTF model reads a buffer outside its file"),
            Self::TooManyElements(n) => write!(f, "the glTF model states {n} elements"),
            Self::Malformed(why) => write!(f, "the glTF model is malformed: {why}"),
        }
    }
}

/// How a texture repeats past its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wrap {
    Clamp,
    Mirror,
    Repeat,
}

/// A decoded picture a material reads, with how it repeats.
#[derive(Clone, Debug)]
pub(crate) struct Texture {
    pub width: u32,
    pub height: u32,
    /// Four bytes per pixel, straight alpha, rows top first.
    pub rgba: Arc<[u8]>,
    pub wrap_s: Wrap,
    pub wrap_t: Wrap,
    /// Whether texels are read nearest rather than blended.
    pub nearest: bool,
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
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
}

/// One drawable part of a mesh, as a triangle list.
#[derive(Clone, Debug, Default)]
pub(crate) struct Primitive {
    pub positions: Vec<V3>,
    pub normals: Option<Vec<V3>>,
    pub uvs: [Option<Vec<[f64; 2]>>; 2],
    /// Linear RGBA.
    pub colours: Option<Vec<[f64; 4]>>,
    pub joints: Option<Vec<[u16; 4]>>,
    pub weights: Option<Vec<[f64; 4]>>,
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
    pub weights: Vec<f64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Skin {
    pub joints: Vec<usize>,
    pub inverse_binds: Vec<M4>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Interpolation {
    Step,
    Linear,
    Cubic,
}

/// What one animation channel moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub times: Vec<f64>,
    /// The output values, flattened: per key `width` values, three times as many for a cubic
    /// spline (in-tangent, value, out-tangent).
    pub values: Vec<f64>,
    pub width: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Animation {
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
}

impl Asset {
    /// The model in `bytes` (binary glTF, or glTF JSON whose buffers are `data:` URIs).
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, AssetError> {
        Self::read_within(bytes, MAX_DECODED_PIXELS)
    }

    /// The model in `bytes`, its images decoded within `pixel_budget` pixels together.
    pub(crate) fn read_within(bytes: &[u8], pixel_budget: u64) -> Result<Self, AssetError> {
        let gltf = Gltf::from_slice(bytes).map_err(|e| AssetError::Document(e.to_string()))?;
        let mut buffers: Vec<Vec<u8>> = Vec::new();
        for buffer in gltf.buffers() {
            let data = match buffer.source() {
                BufferSource::Bin => gltf.blob.clone().unwrap_or_default(),
                BufferSource::Uri(uri) => data_uri(uri).ok_or(AssetError::ExternalBuffer)?,
            };
            buffers.push(data);
        }
        check_accessors(&gltf, &buffers)?;
        let get = |b: Buffer<'_>| buffers.get(b.index()).map(Vec::as_slice);

        // Each image is decoded once, however many textures name it, within one budget.
        let mut images: Vec<Option<Option<Arc<Decoded>>>> = vec![None; gltf.images().len()];
        let mut decoded_pixels = 0u64;
        let textures = gltf
            .textures()
            .map(|t| {
                let index = t.source().index();
                let slot = images.get_mut(index)?;
                let image = slot
                    .get_or_insert_with(|| {
                        decode(&t.source(), &buffers, &mut decoded_pixels, pixel_budget)
                    })
                    .clone()?;
                Some(texture(&t, image))
            })
            .collect::<Vec<_>>();
        let materials = gltf.materials().map(|m| material(&m)).collect();

        let meshes = gltf
            .meshes()
            .map(|mesh| {
                mesh.primitives()
                    .filter_map(|prim| primitive(&prim, get))
                    .collect()
            })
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
                let weights = n
                    .weights()
                    .or_else(|| n.mesh().and_then(|m| m.weights()))
                    .map(|w| w.iter().map(|v| f64::from(*v)).collect())
                    .unwrap_or_default();
                Node {
                    local,
                    mesh: n.mesh().map(|m| m.index()),
                    skin: n.skin().map(|s| s.index()),
                    children: n.children().map(|c| c.index()).collect(),
                    weights,
                }
            })
            .collect();

        let skins = gltf
            .skins()
            .map(|s| {
                let joints: Vec<usize> = s.joints().map(|j| j.index()).collect();
                let inverse_binds = s
                    .reader(get)
                    .read_inverse_bind_matrices()
                    .map(|it| it.map(M4::of_columns).collect())
                    .unwrap_or_else(|| vec![M4::IDENTITY; joints.len()]);
                Skin {
                    joints,
                    inverse_binds,
                }
            })
            .collect();

        let animations = gltf.animations().map(|a| animation(&a, get)).collect();

        let roots = gltf
            .default_scene()
            .or_else(|| gltf.scenes().next())
            .map(|s| s.nodes().map(|n| n.index()).collect())
            .unwrap_or_default();

        Ok(Self {
            nodes,
            roots,
            meshes,
            materials,
            textures,
            skins,
            animations,
        })
    }
}

/// The bytes of a base64 `data:` URI; `None` for any other URI.
fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.strip_prefix("data:")?;
    let (head, data) = rest.split_once(',')?;
    if !head.ends_with(";base64") {
        return None;
    }
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

fn wrap(mode: WrappingMode) -> Wrap {
    match mode {
        WrappingMode::ClampToEdge => Wrap::Clamp,
        WrappingMode::MirroredRepeat => Wrap::Mirror,
        WrappingMode::Repeat => Wrap::Repeat,
    }
}

/// An image's pixels, decoded once and shared by every texture naming it.
#[derive(Debug)]
pub(crate) struct Decoded {
    pub width: u32,
    pub height: u32,
    /// Four bytes per pixel, straight alpha, rows top first.
    pub rgba: Arc<[u8]>,
}

/// `image` decoded, its pixels counted into `spent`; `None` for one that cannot be read or
/// would take `spent` past `budget`, which its materials then draw without.
fn decode(
    image: &Image<'_>,
    buffers: &[Vec<u8>],
    spent: &mut u64,
    budget: u64,
) -> Option<Arc<Decoded>> {
    let (bytes, mime) = match image.source() {
        ImageSource::View { view, mime_type } => {
            let buffer = buffers.get(view.buffer().index())?;
            let start = view.offset();
            (
                buffer
                    .get(start..start.checked_add(view.length())?)?
                    .to_vec(),
                Some(mime_type),
            )
        }
        ImageSource::Uri { uri, mime_type } => (data_uri(uri)?, mime_type),
    };
    let format = match mime {
        Some("image/jpeg") => ImageFormat::Jpeg,
        Some("image/png") => ImageFormat::Png,
        Some("image/webp") => ImageFormat::Webp,
        _ if bytes.starts_with(&[0xFF, 0xD8]) => ImageFormat::Jpeg,
        _ => ImageFormat::Png,
    };
    let data = ImageData {
        format,
        bytes: bytes.into(),
        width: 0,
        height: 0,
    };
    let pixels = slideglance_image::decode(&data).ok()?;
    let (width, height) = (pixels.width, pixels.height);
    let count = u64::from(width) * u64::from(height);
    if count == 0 || spent.saturating_add(count) > budget {
        return None;
    }
    *spent += count;
    Some(Arc::new(Decoded {
        width,
        height,
        rgba: pixels.to_rgba8().into(),
    }))
}

/// A texture: its decoded image and how it is sampled.
fn texture(t: &gltf::Texture<'_>, image: Arc<Decoded>) -> Texture {
    let sampler = t.sampler();
    Texture {
        width: image.width,
        height: image.height,
        rgba: Arc::clone(&image.rgba),
        wrap_s: wrap(sampler.wrap_s()),
        wrap_t: wrap(sampler.wrap_t()),
        nearest: matches!(sampler.mag_filter(), Some(MagFilter::Nearest)),
    }
}

/// Refuses a document whose accessors state more than [`MAX_ELEMENTS`] elements together, or
/// whose accessor reaches past its buffer view or a view past its buffer, before anything is
/// read.
fn check_accessors(gltf: &Gltf, buffers: &[Vec<u8>]) -> Result<(), AssetError> {
    let view_fits = |view: &View<'_>| {
        buffers
            .get(view.buffer().index())
            .and_then(|b| {
                view.offset()
                    .checked_add(view.length())
                    .map(|end| end <= b.len())
            })
            .unwrap_or(false)
    };
    let mut total = 0usize;
    for accessor in gltf.accessors() {
        let count = accessor.count();
        if count == 0 {
            return Err(AssetError::Malformed("an accessor of no elements"));
        }
        total = total.saturating_add(count);
        if total > MAX_ELEMENTS {
            return Err(AssetError::TooManyElements(total));
        }
        let size = accessor.size();
        if let Some(view) = accessor.view() {
            let stride = view.stride().unwrap_or(size);
            let end = (count - 1)
                .checked_mul(stride)
                .and_then(|v| v.checked_add(size))
                .and_then(|v| v.checked_add(accessor.offset()));
            if !view_fits(&view) || end.is_none_or(|e| e > view.length()) {
                return Err(AssetError::Malformed("an accessor past its buffer view"));
            }
        }
        if let Some(sparse) = accessor.sparse() {
            let n = sparse.count();
            if n > count {
                return Err(AssetError::Malformed(
                    "a sparse accessor of more values than elements",
                ));
            }
            let indices = sparse.indices();
            let index_size = match indices.index_type() {
                IndexType::U8 => 1,
                IndexType::U16 => 2,
                IndexType::U32 => 4,
            };
            let values = sparse.values();
            let fits = |view: View<'_>, offset: usize, item: usize| {
                view_fits(&view)
                    && n.checked_mul(item)
                        .and_then(|v| v.checked_add(offset))
                        .is_some_and(|end| end <= view.length())
            };
            if !fits(indices.view(), indices.offset(), index_size)
                || !fits(values.view(), values.offset(), size)
            {
                return Err(AssetError::Malformed("a sparse accessor past its data"));
            }
        }
    }
    Ok(())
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

/// A primitive's vertices and triangles; `None` for points and lines, which a model's picture
/// does not show, and for a primitive with no positions.
fn primitive<'a, 's, F>(prim: &'a gltf::Primitive<'a>, get: F) -> Option<Primitive>
where
    F: Clone + Fn(Buffer<'a>) -> Option<&'s [u8]>,
{
    let reader = prim.reader(get);
    let positions: Vec<V3> = reader.read_positions()?.map(V3::of).collect();
    let n = positions.len();
    let indices: Vec<u32> = match reader.read_indices() {
        Some(i) => i.into_u32().collect(),
        None => (0..u32::try_from(n).ok()?).collect(),
    };
    let triangles: Vec<[u32; 3]> = match prim.mode() {
        Mode::Triangles => indices.as_chunks::<3>().0.to_vec(),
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
            .collect(),
        Mode::TriangleFan => indices
            .get(1..)
            .unwrap_or_default()
            .windows(2)
            .map(|w| [indices[0], w[0], w[1]])
            .collect(),
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip => return None,
    };
    let triangles: Vec<[u32; 3]> = triangles
        .into_iter()
        .filter(|t| t.iter().all(|&i| (i as usize) < n))
        .collect();
    let same_len = |len: usize| len == n;
    let normals = reader
        .read_normals()
        .map(|it| it.map(V3::of).collect::<Vec<_>>())
        .filter(|v| same_len(v.len()));
    let uv = |set| {
        reader
            .read_tex_coords(set)
            .map(|it| {
                it.into_f32()
                    .map(|[u, v]| [f64::from(u), f64::from(v)])
                    .collect::<Vec<_>>()
            })
            .filter(|v| same_len(v.len()))
    };
    let colours = reader
        .read_colors(0)
        .map(|it| {
            it.into_rgba_f32()
                .map(|c| c.map(f64::from))
                .collect::<Vec<_>>()
        })
        .filter(|v| same_len(v.len()));
    let joints = reader
        .read_joints(0)
        .map(|it| it.into_u16().collect::<Vec<_>>())
        .filter(|v| same_len(v.len()));
    let weights = reader
        .read_weights(0)
        .map(|it| it.into_f32().map(|w| w.map(f64::from)).collect::<Vec<_>>())
        .filter(|v| same_len(v.len()));
    let targets = reader
        .read_morph_targets()
        .map(|(p, nrm, _)| MorphTarget {
            positions: p
                .map(|it| it.map(V3::of).collect::<Vec<_>>())
                .filter(|v| same_len(v.len()))
                .unwrap_or_default(),
            normals: nrm
                .map(|it| it.map(V3::of).collect::<Vec<_>>())
                .filter(|v| same_len(v.len()))
                .unwrap_or_default(),
        })
        .collect();
    Some(Primitive {
        positions,
        normals,
        uvs: [uv(0), uv(1)],
        colours,
        joints,
        weights,
        targets,
        triangles,
        material: prim.material().index(),
    })
}

fn animation<'a, 's, F>(a: &'a gltf::Animation<'a>, get: F) -> Animation
where
    F: Clone + Fn(Buffer<'a>) -> Option<&'s [u8]>,
{
    let mut channels = Vec::new();
    for ch in a.channels() {
        let reader = ch.reader(get.clone());
        let Some(times) = reader.read_inputs() else {
            continue;
        };
        let times: Vec<f64> = times.map(f64::from).collect();
        let Some(outputs) = reader.read_outputs() else {
            continue;
        };
        let (path, width, values): (Path, usize, Vec<f64>) = match outputs {
            ReadOutputs::Translations(it) => (
                Path::Translation,
                3,
                it.flat_map(|v| v.map(f64::from)).collect(),
            ),
            ReadOutputs::Rotations(it) => (
                Path::Rotation,
                4,
                it.into_f32().flat_map(|v| v.map(f64::from)).collect(),
            ),
            ReadOutputs::Scales(it) => {
                (Path::Scale, 3, it.flat_map(|v| v.map(f64::from)).collect())
            }
            ReadOutputs::MorphTargetWeights(it) => {
                let values: Vec<f64> = it.into_f32().map(f64::from).collect();
                let keys = times.len().max(1);
                let interp_width = if ch.sampler().interpolation() == GltfInterpolation::CubicSpline
                {
                    3
                } else {
                    1
                };
                (Path::Weights, values.len() / keys / interp_width, values)
            }
        };
        if matches!(ch.target().property(), Property::MorphTargetWeights) != (path == Path::Weights)
            || width == 0
        {
            continue;
        }
        let interpolation = match ch.sampler().interpolation() {
            GltfInterpolation::Step => Interpolation::Step,
            GltfInterpolation::Linear => Interpolation::Linear,
            GltfInterpolation::CubicSpline => Interpolation::Cubic,
        };
        let per_key = if interpolation == Interpolation::Cubic {
            3 * width
        } else {
            width
        };
        if times.is_empty() || values.len() < times.len() * per_key {
            continue;
        }
        channels.push(Channel {
            node: ch.target().node().index(),
            path,
            interpolation,
            times,
            values,
            width,
        });
    }
    let duration = channels
        .iter()
        .filter_map(|c| c.times.last().copied())
        .fold(0.0, f64::max);
    Animation { channels, duration }
}
