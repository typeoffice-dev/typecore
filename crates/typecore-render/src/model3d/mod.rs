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
mod budget;
mod cache;
mod environment;
mod faces;
mod file;
mod math;
mod pose;
mod raster;
mod scene;
mod shade;
mod textures;

use std::sync::Arc;

use typecore_draw::{Alpha, Group, ImageData, Item, NodeKey, Picture, Rect};
use typecore_model::element::ElementView;
use typecore_model::schema::{a, am3d};

use self::asset::{AlphaMode, Asset, Material};
pub(crate) use self::budget::PAGE;
use self::environment::OFFICE;
use self::faces::{Eye, SceneShader, flat_normal};
use self::math::{M4, V3};
use self::pose::Posed;
use self::raster::{Cover, ScreenTri};
use self::scene::{Projection, Scene, Viewport};
use crate::error::RenderError;
use crate::frame_content::fallback;
use crate::page_work::PageWork;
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
    let asset = match read(&bytes, &mut r.models) {
        Ok(asset) => asset,
        Err(why) => return stored(r, part, place, frame, key, why).map(Some),
    };
    let frame_box = Frame::of(xfrm.value);
    let Some(layout) = Layout::of(&scene.viewport, model, &frame_box) else {
        return stored(r, part, place, frame, key, MODEL_TOO_LARGE).map(Some);
    };
    let posing = pose::posing(&asset).map(budget::posing);
    if !posing.is_some_and(|posing| r.models.take(posing)) {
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
    let left = r.models;
    let drawn = cache::picture(&bytes, &scene, moment, &layout, left, || {
        render(&asset, &scene, moment, &layout, left)
    })?;
    let Some(image) = drawn.image.filter(|_| left.holds(drawn.units)) else {
        return stored(r, part, place, frame, key, MODEL_TOO_LARGE).map(Some);
    };
    r.models.take(drawn.units);
    let Some(id) = r.list.add_image(image) else {
        return Ok(Some(None));
    };
    let picture = Picture::new(id, layout.dest, None)?;
    let mut group = Group::new(vec![Item::Picture(picture)]);
    group.transform = frame_box.affine();
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, &frame.non_visual, part);
    let _ = place;
    Ok(Some(Some(Item::Group(group))))
}

/// The model in `bytes`, or why it is not drawn. What looking it up and reading it takes is taken
/// from `left` whatever comes of the model after: the cache keeps a few, so a page that shows
/// more of them reads each again.
fn read(bytes: &[u8], left: &mut PageWork) -> Result<Arc<Asset>, &'static str> {
    if !left.take(budget::looking_up(bytes.len())) {
        return Err(MODEL_TOO_LARGE);
    }
    let Ok(asset) = cache::asset(bytes) else {
        left.take(budget::UNREADABLE);
        return Err(MODEL_UNREADABLE);
    };
    if left.take(budget::reading(asset.bytes, asset.read_pixels)) {
        Ok(asset)
    } else {
        Err(MODEL_TOO_LARGE)
    }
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

/// What drawing a model came to.
#[derive(Clone, Debug)]
pub(crate) struct Drawn {
    /// Its picture; `None` where drawing it takes more work than was left.
    pub image: Option<ImageData>,
    /// The work drawing it takes once it is posed.
    pub units: u64,
}

/// The model drawn into its picture, where `left` holds the work that takes.
fn render(
    asset: &Asset,
    scene: &Scene,
    moment: Option<(usize, f64)>,
    layout: &Layout,
    left: PageWork,
) -> Result<Drawn, RenderError> {
    let (width, height) = (layout.width, layout.height);
    let placement = scene.placement.matrix();
    let posed = pose::pose(asset, moment, &placement);
    let eye = match scene.camera.projection {
        Projection::Perspective { .. } => Eye::At(scene.camera.pos),
        Projection::Orthographic { .. } => Eye::Towards(
            (scene.camera.pos - scene.camera.look_at)
                .normalized()
                .unwrap_or(V3::new(0.0, 0.0, 1.0)),
        ),
    };
    let default_material = Material::default();
    let material = |of: &Posed<'_>| {
        of.primitive
            .material
            .and_then(|m| asset.materials.get(m))
            .unwrap_or(&default_material)
    };
    let mut shader = SceneShader {
        posed: &posed,
        drawn: Vec::new(),
        materials: posed.iter().map(material).collect(),
        textures: &asset.textures,
        scene,
        eye,
        env: &OFFICE,
    };
    let mut tris = Vec::new();
    // A camera that looks nowhere sees nothing.
    if let Some(view) = scene.camera.view() {
        for (of, (one, mat)) in posed.iter().zip(&shader.materials).enumerate() {
            for t in 0..one.primitive.triangles.len() {
                let corners = one.wound(t).map(|i| one.vertices[i].pos);
                if flat_normal(corners).is_none() {
                    continue;
                }
                let index = shader.drawn.len();
                let before = tris.len();
                tris.extend(
                    project(corners, &view, scene, layout, index, mat)
                        .into_iter()
                        // A single-sided material shows only its front.
                        .filter(|s| {
                            let [a, b, c] = s.xy;
                            mat.double_sided
                                || (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) < 0.0
                        }),
                );
                if tris.len() > before {
                    // Every index of a posed scene fits: it draws `MAX_DRAWN_TRIANGLES` at most.
                    shader.drawn.push((of as u32, t as u32));
                }
            }
        }
    }
    let reach = raster::reach(width, height, layout.clip, &tris);
    let units = budget::drawing(reach, width * height, scene.lights.len());
    if !left.holds(units) {
        return Ok(Drawn { image: None, units });
    }
    let picture = raster::draw(width, height, layout.clip, &tris, &shader);
    let image = ImageData::rgba8(
        picture.width as u32,
        picture.height as u32,
        Alpha::Straight,
        Arc::from(picture.rgba),
    )?;
    Ok(Drawn {
        image: Some(image),
        units,
    })
}

/// A triangle of the scene on the picture: cut by the near plane, projected, the pieces
/// carrying their corners' places in the source triangle.
fn project(
    corners: [V3; 3],
    view: &M4,
    scene: &Scene,
    layout: &Layout,
    index: usize,
    mat: &Material,
) -> Vec<ScreenTri> {
    let cam: [V3; 3] = corners.map(|corner| view.point(corner));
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
    let cover = match mat.alpha {
        AlphaMode::Opaque => Cover::Opaque,
        AlphaMode::Mask(_) => Cover::Masked,
        AlphaMode::Blend => Cover::Blended,
    };
    (1..pts.len() - 1)
        .map(|k| {
            let (a, b, c) = (&pts[0], &pts[k], &pts[k + 1]);
            ScreenTri {
                xy: [a.0.0, b.0.0, c.0.0],
                key: [a.0.1, b.0.1, c.0.1],
                inv_w: [a.0.2, b.0.2, c.0.2],
                source: [a.1, b.1, c.1],
                index,
                cover,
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
mod hostile_tests;
#[cfg(test)]
mod tests;
