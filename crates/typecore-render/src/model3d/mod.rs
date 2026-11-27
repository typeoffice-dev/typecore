//! A 3D model (`am3d:model3d`) drawn as PowerPoint draws it: its glTF file posed and placed in
//! its scene, lit, and rendered into a picture at 300 pixels to the inch, which every backend
//! draws as it draws any picture.
//!
//! PowerPoint 16.114 writes a model into its PDF as one 300 ppi image with a soft mask: for an
//! object viewport, the viewport's square grown 9 pixels left and up and 8 right and down
//! (1217 pixels for a 4 inch viewport), the scene's centre 4 pixels right of and below the
//! image's and the model drawn over the whole image; for a window viewport, the frame's box,
//! the scene's height spanning the frame's. PowerPoint crops the image at the page's edge,
//! which hides nothing a page shows (`testing/powerpoint-probes/model3d`).
//!
//! One edit to the frame draws its picture again; a picture whose model and scene are unchanged
//! comes from a cache keyed by both, so an edit elsewhere on the page reuses it.

mod asset;
mod cache;
mod environment;
mod math;
mod pose;
mod raster;
mod scene;
mod shade;

use std::sync::Arc;

use slideglance_draw::{Alpha, Group, ImageData, Item, NodeKey, Picture, Rect};
use typecore_model::element::ElementView;
use typecore_model::schema::{a, am3d};

use self::asset::{AlphaMode, Asset, Material, TexRef, Texture, Wrap};
use self::environment::{Environment, OFFICE};
use self::math::{M4, V3};
use self::pose::Posed;
use self::raster::{ScreenTri, Shader};
use self::scene::{Projection, Scene, Viewport};
use self::shade::{Surface, display, linear_of_srgb};
use crate::error::RenderError;
use crate::frame_content::fallback;
use crate::picture;
use crate::renderer::{Part, Place, Renderer};
use crate::transform::Frame;
use crate::units::px;

/// What a model frame drawn from the picture the document stores of it approximates, by cause.
pub(crate) const MODEL_UNREADABLE: &str =
    "a 3D model whose glTF file cannot be read, drawn from the picture the document stores of it";
pub(crate) const MODEL_LINKED: &str =
    "a 3D model linked from outside the document, drawn from the picture the document stores of it";
pub(crate) const MODEL_NO_SCENE: &str =
    "a 3D model without its camera or viewport, drawn from the picture the document stores of it";
pub(crate) const MODEL_TOO_LARGE: &str = "a 3D model or its picture past the renderer's budget, drawn from the picture the document stores of it";
/// Why a model frame draws nothing.
pub(crate) const MODEL_NOT_DRAWN: &str =
    "a 3D model that cannot be read and whose document stores no picture of it";

/// EMU in one pixel of the model's picture (300 to the inch).
const EMU_PER_PICTURE_PX: f64 = 914_400.0 / 300.0;

/// What an object viewport's picture adds around its square, in picture pixels.
const PAD_BEFORE: f64 = 9.0;
const PAD_AFTER: f64 = 8.0;

/// How far right of and below an object viewport picture's centre the scene's centre lies.
const OBJECT_CENTRE_SHIFT: f64 = 4.0;

/// The most pixels a model's picture holds: past it the picture is drawn at a lower density
/// (PowerPoint caps its model pictures too).
const PICTURE_PIXELS: u64 = 4096 * 4096;

/// The longest side a model's picture has, which bounds the rasteriser's band buffers.
const PICTURE_SIDE: u64 = 8192;

/// The closest a point may come to a perspective camera, in metres; nearer is cut away.
const NEAR: f64 = 1e-3;

/// The `am3d:model3d` a frame's graphic shows.
fn model_of(graphic: Option<&a::GraphicalObject>) -> Option<&am3d::Model3D> {
    graphic?
        .graphic_data
        .as_deref()?
        .content
        .iter()
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Model3D(m) => Some(&**m),
            _ => None,
        })
}

/// The picture a model frame shows, `None` for a frame that shows no model. `Some(None)`
/// draws nothing.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    frame: &ElementView<'a>,
    key: &str,
) -> Result<Option<Option<Item>>, RenderError> {
    let Some(model) = model_of(frame.graphic) else {
        return Ok(None);
    };
    let Some(xfrm) = part.inheritance().frame(frame)? else {
        return Ok(Some(None));
    };
    let paints = r.paints(part);
    let Some(scene) = Scene::read(&paints, model)? else {
        return stored(r, part, place, frame, key, MODEL_NO_SCENE).map(Some);
    };
    let Some(bytes) = model.r_embed.as_deref().and_then(|id| paints.asset(id)) else {
        let why = if model.r_link.is_some() {
            MODEL_LINKED
        } else {
            MODEL_UNREADABLE
        };
        return stored(r, part, place, frame, key, why).map(Some);
    };
    let Ok(asset) = cache::asset(&bytes) else {
        return stored(r, part, place, frame, key, MODEL_UNREADABLE).map(Some);
    };
    let frame_box = Frame::of(xfrm.value);
    let Some(layout) = Layout::of(&scene.viewport, model, &frame_box) else {
        return stored(r, part, place, frame, key, MODEL_TOO_LARGE).map(Some);
    };
    if !pose::within_budget(&asset) {
        return stored(r, part, place, frame, key, MODEL_TOO_LARGE).map(Some);
    }
    // PowerPoint's picture shows the model's rest pose whatever its embedded animation and
    // poster frame (`model3d`, spin-poster0, spin-poster50, spin-noposter and spin-noext, an
    // animation starting a quarter turn from the rest pose); a show poses it where the
    // animation stands.
    let moment = r
        .style
        .filter(|(k, _)| *k == key)
        .and_then(|(_, style)| style.animation)
        .and_then(|(index, share)| {
            let anim = asset.animations.get(index)?;
            Some((index, anim.duration * share.clamp(0.0, 1.0)))
        });
    let image = cache::picture(&bytes, &scene, moment, &layout, || {
        render(&asset, &scene, moment, &layout)
    })?;
    let Some(id) = r.list.add_image(image) else {
        return Ok(Some(None));
    };
    let picture = Picture::new(id, layout.dest, None)?;
    let mut group = Group::new(vec![Item::Picture(picture)]);
    group.transform = frame_box.affine();
    group.key = Some(NodeKey::new(key)?);
    group.link = frame
        .non_visual
        .click
        .and_then(|h| r.links.link(h, part.rels));
    let _ = place;
    Ok(Some(Some(Item::Group(group))))
}

/// The picture the document stores of `frame`, drawn and reported as approximating the model for
/// `why`; nothing, reported as not drawn, where it stores none.
fn stored<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    frame: &ElementView<'a>,
    key: &str,
    why: &'static str,
) -> Result<Option<Item>, RenderError> {
    let Some(stored) = fallback(r, frame) else {
        r.not_drawn(key, MODEL_NOT_DRAWN)?;
        return Ok(None);
    };
    r.approximated(key, why);
    picture::draw(r, part, place, &stored, key)
}

/// Where a model's picture lies in its frame and how the scene maps onto it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    /// The picture's size in pixels.
    pub width: usize,
    pub height: usize,
    /// Where it is drawn, in the frame's own space (renderer pixels).
    pub dest: Rect,
    /// The picture pixel the scene's centre falls on.
    pub centre: (f64, f64),
    /// Picture pixels the projection's unit side spans.
    pub span: f64,
    /// The part of the picture drawn into: `x0, y0, x1, y1`.
    pub clip: (f64, f64, f64, f64),
}

impl Layout {
    /// Where `viewport` puts the picture in `frame`, at 300 pixels to the inch, or at fewer
    /// where that many pixels would pass [`PICTURE_PIXELS`] or [`PICTURE_SIDE`]; `None` for a
    /// viewport or a frame of no finite size.
    fn of(viewport: &Viewport, model: &am3d::Model3D, frame: &Frame) -> Option<Self> {
        // `am3d:spPr`'s offset moves the picture within the frame; its extent is not read.
        let off = model
            .sp_pr
            .as_deref()
            .and_then(|s| s.xfrm.as_deref())
            .and_then(|x| x.off.as_deref());
        let dx = off.and_then(|o| o.x).map_or(0.0, |v| px(v.0));
        let dy = off.and_then(|o| o.y).map_or(0.0, |v| px(v.0));
        let finite = |v: f64| v.is_finite().then_some(v);
        let (dx, dy) = (finite(dx)?, finite(dy)?);
        // Picture pixels at 300 to the inch, before the budget.
        let (w300, h300) = match *viewport {
            Viewport::Object { size } => {
                let side = (size as f64 / EMU_PER_PICTURE_PX).round().max(1.0);
                (side + PAD_BEFORE + PAD_AFTER, side + PAD_BEFORE + PAD_AFTER)
            }
            Viewport::Window => (
                (frame.w * 300.0 / 96.0).round().max(1.0),
                (frame.h * 300.0 / 96.0).round().max(1.0),
            ),
        };
        let (w300, h300) = (finite(w300)?, finite(h300)?);
        // The density the budget allows, a share of 300 to the inch.
        let k = 1f64
            .min((PICTURE_PIXELS as f64 / (w300 * h300)).sqrt())
            .min(PICTURE_SIDE as f64 / w300.max(h300));
        let to_px = 300.0 / 96.0 * k;
        let width = (w300 * k).floor().max(1.0);
        let height = (h300 * k).floor().max(1.0);
        let pixels = (width as usize).checked_mul(height as usize)?;
        if pixels as u64 > PICTURE_PIXELS {
            return None;
        }
        Some(match *viewport {
            Viewport::Object { size } => {
                let side = (size as f64 / EMU_PER_PICTURE_PX).round().max(1.0) * k;
                let before = PAD_BEFORE * k;
                let side96 = px(size);
                let (cx, cy) = (frame.w / 2.0 + dx, frame.h / 2.0 + dy);
                let left = cx - side96 / 2.0 - before / to_px;
                let top = cy - side96 / 2.0 - before / to_px;
                let centre = width / 2.0 + OBJECT_CENTRE_SHIFT * k;
                Self {
                    width: width as usize,
                    height: height as usize,
                    dest: Rect::new(finite(left)?, finite(top)?, width / to_px, height / to_px),
                    centre: (centre, centre),
                    span: side,
                    clip: (0.0, 0.0, width, height),
                }
            }
            Viewport::Window => Self {
                width: width as usize,
                height: height as usize,
                dest: Rect::new(dx, dy, width / to_px, height / to_px),
                centre: (width / 2.0, height / 2.0),
                span: height,
                clip: (0.0, 0.0, width, height),
            },
        })
    }
}

/// A triangle's corners in the scene, for the shader.
struct Corner {
    pos: V3,
    normal: Option<V3>,
    uv: [[f64; 2]; 2],
    colour: [f64; 4],
}

/// Everything the shader reads, per source triangle.
struct SceneShader<'a> {
    corners: Vec<[Corner; 3]>,
    /// The flat normal of each triangle, as wound in the scene.
    faces: Vec<V3>,
    materials: Vec<&'a Material>,
    textures: &'a [Option<Texture>],
    scene: &'a Scene,
    eye: Eye,
    env: &'a Environment,
}

/// Where the viewer is: a point for a perspective camera, a direction for an orthographic one.
#[derive(Clone, Copy)]
enum Eye {
    At(V3),
    Towards(V3),
}

fn sample(textures: &[Option<Texture>], t: Option<TexRef>, uv: [[f64; 2]; 2]) -> Option<[f64; 4]> {
    let t = t?;
    let tex = textures.get(t.texture)?.as_ref()?;
    let [u, v] = uv[usize::try_from(t.set).ok()?.min(1)];
    let coord = |c: f64, n: u32, wrap: Wrap| -> f64 {
        let n = f64::from(n);
        let c = match wrap {
            Wrap::Repeat => c - c.floor(),
            Wrap::Mirror => {
                let f = c - 2.0 * (c / 2.0).floor();
                if f > 1.0 { 2.0 - f } else { f }
            }
            Wrap::Clamp => c.clamp(0.0, 1.0),
        };
        c * n - 0.5
    };
    let (x, y) = (
        coord(u, tex.width, tex.wrap_s),
        coord(v, tex.height, tex.wrap_t),
    );
    let texel = |ix: i64, iy: i64| -> [f64; 4] {
        let fix = |i: i64, n: u32, wrap: Wrap| -> usize {
            let n = i64::from(n);
            let i = match wrap {
                Wrap::Repeat => i.rem_euclid(n),
                Wrap::Mirror | Wrap::Clamp => i.clamp(0, n - 1),
            };
            i as usize
        };
        let (px_, py_) = (
            fix(ix, tex.width, tex.wrap_s),
            fix(iy, tex.height, tex.wrap_t),
        );
        let at = (py_ * tex.width as usize + px_) * 4;
        let b = &tex.rgba[at..at + 4];
        [b[0], b[1], b[2], b[3]].map(|c| f64::from(c) / 255.0)
    };
    if tex.nearest {
        return Some(texel(x.round() as i64, y.round() as i64));
    }
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i64, y0 as i64);
    let (a, b, c, d) = (
        texel(ix, iy),
        texel(ix + 1, iy),
        texel(ix, iy + 1),
        texel(ix + 1, iy + 1),
    );
    let mut out = [0.0; 4];
    for k in 0..4 {
        out[k] =
            (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
    }
    Some(out)
}

impl Shader for SceneShader<'_> {
    fn shade(&self, index: usize, b: [f64; 3], front: bool) -> Option<[f64; 4]> {
        let corners = &self.corners[index];
        let mat = self.materials[index];
        let pos = corners[0].pos * b[0] + corners[1].pos * b[1] + corners[2].pos * b[2];
        let mut uv = [[0.0; 2]; 2];
        for (set, out) in uv.iter_mut().enumerate() {
            for (k, v) in out.iter_mut().enumerate() {
                *v = corners.iter().zip(b).map(|(c, w)| c.uv[set][k] * w).sum();
            }
        }
        let mut colour = [0.0; 4];
        for (k, out) in colour.iter_mut().enumerate() {
            *out = corners.iter().zip(b).map(|(c, w)| c.colour[k] * w).sum();
        }
        let face = self.faces[index];
        let mut n = match (corners[0].normal, corners[1].normal, corners[2].normal) {
            (Some(a), Some(bn), Some(c)) => (a * b[0] + bn * b[1] + c * b[2])
                .normalized()
                .unwrap_or(face),
            _ => face,
        };
        if !front {
            n = -n;
        }
        let view = match self.eye {
            Eye::At(e) => (e - pos).normalized().unwrap_or(V3::new(0.0, 0.0, 1.0)),
            Eye::Towards(d) => d,
        };
        let tex = |t| sample(self.textures, t, uv);
        let mut base = [
            mat.base[0] * colour[0],
            mat.base[1] * colour[1],
            mat.base[2] * colour[2],
            mat.base[3] * colour[3],
        ];
        if let Some(t) = tex(mat.base_texture) {
            for k in 0..3 {
                base[k] *= linear_of_srgb(t[k]);
            }
            base[3] *= t[3];
        }
        let alpha = match mat.alpha {
            AlphaMode::Opaque => 1.0,
            AlphaMode::Mask(cut) if base[3] < cut => return None,
            AlphaMode::Mask(_) => 1.0,
            AlphaMode::Blend => base[3].clamp(0.0, 1.0),
        };
        let (mut metallic, mut roughness) = (mat.metallic, mat.roughness);
        if let Some(t) = tex(mat.metal_rough_texture) {
            roughness *= t[1];
            metallic *= t[2];
        }
        let occlusion = tex(mat.occlusion_texture).map_or(1.0, |t| {
            let k = mat.occlusion_texture.map_or(1.0, |o| o.amount);
            1.0 + k * (t[0] - 1.0)
        });
        let mut emissive = mat.emissive;
        if let Some(t) = tex(mat.emissive_texture) {
            emissive = emissive.scaled(V3::new(
                linear_of_srgb(t[0]),
                linear_of_srgb(t[1]),
                linear_of_srgb(t[2]),
            ));
        }
        if let (Some(t), Some(tr)) = (tex(mat.normal_texture), mat.normal_texture) {
            n = mapped_normal(corners, b, n, t, tr.amount, front, tr.set).unwrap_or(n);
        }
        let surface = Surface {
            base: V3::new(base[0], base[1], base[2]),
            metallic,
            roughness,
            occlusion,
            emissive,
        };
        let out = shade::radiance(
            &surface,
            pos,
            n,
            view,
            &self.scene.lights,
            self.scene.ambient,
            self.env,
        );
        Some([display(out.x), display(out.y), display(out.z), alpha])
    }
}

/// The normal a tangent-space normal map gives at a point, the tangent frame taken from the
/// triangle's positions and UVs.
fn mapped_normal(
    c: &[Corner; 3],
    _b: [f64; 3],
    n: V3,
    texel: [f64; 4],
    scale: f64,
    front: bool,
    set: u32,
) -> Option<V3> {
    let set = usize::try_from(set).ok()?.min(1);
    let e1 = c[1].pos - c[0].pos;
    let e2 = c[2].pos - c[0].pos;
    let (du1, dv1) = (
        c[1].uv[set][0] - c[0].uv[set][0],
        c[1].uv[set][1] - c[0].uv[set][1],
    );
    let (du2, dv2) = (
        c[2].uv[set][0] - c[0].uv[set][0],
        c[2].uv[set][1] - c[0].uv[set][1],
    );
    let det = du1 * dv2 - du2 * dv1;
    if det.abs() < 1e-12 {
        return None;
    }
    let r = 1.0 / det;
    let t = (e1 * dv2 - e2 * dv1) * r;
    // glTF's V runs down the texture, so the bitangent follows -dV.
    let bt = (e2 * du1 - e1 * du2) * r;
    let t = (t - n * n.dot(t)).normalized()?;
    let mut bt = (bt - n * n.dot(bt) - t * t.dot(bt)).normalized()?;
    if !front {
        bt = -bt;
    }
    let (x, y, z) = (
        (texel[0] * 2.0 - 1.0) * scale,
        (texel[1] * 2.0 - 1.0) * scale,
        texel[2] * 2.0 - 1.0,
    );
    (t * x + bt * y + n * z).normalized()
}

/// The model drawn into its picture.
fn render(
    asset: &Asset,
    scene: &Scene,
    moment: Option<(usize, f64)>,
    layout: &Layout,
) -> Result<ImageData, RenderError> {
    let placement = scene.placement.matrix();
    let posed = pose::pose(asset, moment, &placement);
    let empty = || {
        ImageData::rgba8(
            layout.width as u32,
            layout.height as u32,
            Alpha::Straight,
            vec![0u8; layout.width * layout.height * 4].into(),
        )
    };
    let Some(view) = scene.camera.view() else {
        return Ok(empty()?);
    };
    let eye = match scene.camera.projection {
        Projection::Perspective { .. } => Eye::At(scene.camera.pos),
        Projection::Orthographic { .. } => Eye::Towards(
            (scene.camera.pos - scene.camera.look_at)
                .normalized()
                .unwrap_or(V3::new(0.0, 0.0, 1.0)),
        ),
    };
    let default_material = Material::default();
    let mut shader = SceneShader {
        corners: Vec::new(),
        faces: Vec::new(),
        materials: Vec::new(),
        textures: &asset.textures,
        scene,
        eye,
        env: &OFFICE,
    };
    let mut tris = Vec::new();
    for Posed {
        primitive,
        vertices,
        mirrored,
    } in &posed
    {
        let mat = primitive
            .material
            .and_then(|m| asset.materials.get(m))
            .unwrap_or(&default_material);
        for t in &primitive.triangles {
            let mut idx = t.map(|i| i as usize);
            if *mirrored {
                idx.swap(1, 2);
            }
            let corner = |i: usize| Corner {
                pos: vertices[i].pos,
                normal: vertices[i].normal,
                uv: [0, 1].map(|s| {
                    primitive.uvs[s]
                        .as_ref()
                        .and_then(|v| v.get(i))
                        .copied()
                        .unwrap_or([0.0, 0.0])
                }),
                colour: primitive
                    .colours
                    .as_ref()
                    .and_then(|c| c.get(i))
                    .copied()
                    .unwrap_or([1.0; 4]),
            };
            let corners = [corner(idx[0]), corner(idx[1]), corner(idx[2])];
            let Some(face) = (corners[1].pos - corners[0].pos)
                .cross(corners[2].pos - corners[0].pos)
                .normalized()
            else {
                continue;
            };
            let index = shader.corners.len();
            let screen = project(&corners, &view, scene, layout, index, mat);
            if screen.is_empty() {
                continue;
            }
            // A single-sided material shows only its front.
            let screen: Vec<ScreenTri> = if mat.double_sided {
                screen
            } else {
                screen
                    .into_iter()
                    .filter(|s| {
                        let [a, b, c] = s.xy;
                        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) < 0.0
                    })
                    .collect()
            };
            if screen.is_empty() {
                continue;
            }
            shader.corners.push(corners);
            shader.faces.push(face);
            shader.materials.push(mat);
            tris.extend(screen);
        }
    }
    let picture = raster::draw(layout.width, layout.height, layout.clip, &tris, &shader);
    Ok(ImageData::rgba8(
        picture.width as u32,
        picture.height as u32,
        Alpha::Straight,
        Arc::from(picture.rgba),
    )?)
}

/// A triangle of the scene on the picture: cut by the near plane, projected, the pieces
/// carrying their corners' places in the source triangle.
fn project(
    corners: &[Corner; 3],
    view: &M4,
    scene: &Scene,
    layout: &Layout,
    index: usize,
    mat: &Material,
) -> Vec<ScreenTri> {
    let cam: [V3; 3] = [0, 1, 2].map(|k| view.point(corners[k].pos));
    let unit = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut poly: Vec<(V3, [f64; 3])> = (0..3).map(|k| (cam[k], unit[k])).collect();
    let perspective = matches!(scene.camera.projection, Projection::Perspective { .. });
    if perspective {
        poly = clip_near(&poly);
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    let to_screen = |p: V3| -> ((f64, f64), f64, f64) {
        match scene.camera.projection {
            Projection::Perspective { fov } => {
                let d = -p.z;
                let f = layout.span / 2.0 / libm::tan(fov / 2.0);
                (
                    (layout.centre.0 + p.x / d * f, layout.centre.1 - p.y / d * f),
                    1.0 / d,
                    1.0 / d,
                )
            }
            Projection::Orthographic { size } => {
                let k = layout.span / size.max(1e-9);
                (
                    (layout.centre.0 + p.x * k, layout.centre.1 - p.y * k),
                    p.z,
                    1.0,
                )
            }
        }
    };
    let pts: Vec<_> = poly.iter().map(|(p, b)| (to_screen(*p), *b)).collect();
    let blend = mat.alpha == AlphaMode::Blend;
    (1..pts.len() - 1)
        .map(|k| {
            let (a, b, c) = (&pts[0], &pts[k], &pts[k + 1]);
            ScreenTri {
                xy: [a.0.0, b.0.0, c.0.0],
                key: [a.0.1, b.0.1, c.0.1],
                inv_w: [a.0.2, b.0.2, c.0.2],
                source: [a.1, b.1, c.1],
                index,
                blend,
            }
        })
        .collect()
}

/// The polygon `poly` (camera space) cut to the part in front of the near plane.
fn clip_near(poly: &[(V3, [f64; 3])]) -> Vec<(V3, [f64; 3])> {
    let inside = |p: &V3| -p.z >= NEAR;
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, ba) = poly[i];
        let (b, bb) = poly[(i + 1) % poly.len()];
        let (ia, ib) = (inside(&a), inside(&b));
        if ia {
            out.push((a, ba));
        }
        if ia != ib {
            let t = (-NEAR - a.z) / (b.z - a.z);
            let mut w = [0.0; 3];
            for k in 0..3 {
                w[k] = ba[k] + (bb[k] - ba[k]) * t;
            }
            out.push((a.lerp(b, t), w));
        }
    }
    out
}

#[cfg(test)]
mod tests;
