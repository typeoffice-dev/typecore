//! `a:scene3d` and `a:sp3d` read into the values the 3D rules work on:
//! lengths in pixels, angles in degrees, colours resolved.
//!
//! A preset token the schema does not name, and a required attribute that
//! is absent, read as the value PowerPoint gives a shape whose 3D format
//! names none: `orthographicFront`, `threePt` from `t`, `warmMatte`, and a
//! six point `circle` bevel (SlideGlance 1's parser did the same).

use typecore_color::ResolvedColor;
use typecore_model::resolve::{AppliedShape, SchemaColor};
use typecore_model::schema::a;

use super::camera::Placing;
use crate::error::RenderError;
use crate::spec::Paints;
use crate::units::{degrees, emu_px, fraction, px};

/// The schema default of a bevel's `@w` and `@h`: 76200 EMU, six points.
const DEFAULT_BEVEL_EMU: i64 = 76_200;

/// `a:rot` inside `a:camera` or `a:lightRig`, in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Rotation {
    /// About the horizontal axis.
    pub lat: f64,
    /// About the vertical axis.
    pub lon: f64,
    /// About the view axis.
    pub rev: f64,
}

/// `a:scene3d`: the camera a shape is seen through and the rig it is lit by.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSpec {
    pub camera: a::PresetCameraType,
    pub rig: a::LightRigType,
    pub direction: a::LightRigDirection,
    /// `a:camera/a:rot`; `None` keeps the preset's own turn.
    pub(crate) rotation: Option<Rotation>,
    /// `a:camera @fov` in degrees; `None` keeps the preset's.
    pub fov: Option<f64>,
    /// `a:lightRig/a:rot`: the rig turned in space, in place of its
    /// direction.
    pub(crate) rig_rotation: Option<Rotation>,
    /// `a:camera @zoom` as a factor: the picture scaled about the shape's
    /// centre.
    pub zoom: f64,
    /// `a:backdrop`: the plane a shadow is laid on.
    pub(crate) backdrop: Option<Backdrop>,
}

/// `a:backdrop`: a plane through `anchor` (px from the shape's top-left
/// corner, `y` down and `z` toward the viewer) facing `norm`, its `up`
/// giving the direction a shadow's downward axis lies along.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Backdrop {
    pub anchor: [f64; 3],
    pub norm: [f64; 3],
    pub up: [f64; 3],
}

impl Default for SceneSpec {
    fn default() -> Self {
        Self {
            camera: a::PresetCameraType::OrthographicFront,
            rig: a::LightRigType::ThreePt,
            direction: a::LightRigDirection::T,
            rotation: None,
            fov: None,
            rig_rotation: None,
            zoom: 1.0,
            backdrop: None,
        }
    }
}

/// `a:bevelT` or `a:bevelB`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BevelSpec {
    pub preset: a::BevelPresetType,
    /// How far the bevel reaches into the shape, in px.
    pub width: f64,
    /// How far it rises, in px.
    pub height: f64,
}

impl Default for BevelSpec {
    fn default() -> Self {
        Self {
            preset: a::BevelPresetType::Circle,
            width: px(DEFAULT_BEVEL_EMU),
            height: px(DEFAULT_BEVEL_EMU),
        }
    }
}

/// `a:sp3d`: a shape's own 3D format.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ShapeSpec {
    pub bevel_top: Option<BevelSpec>,
    pub bevel_bottom: Option<BevelSpec>,
    /// `@extrusionH`, in px.
    pub extrusion: f64,
    /// `@z`: the shape lifted toward the viewer, in px.
    pub lift: f64,
    /// `@contourW`, in px.
    pub contour_width: f64,
    /// `a:contourClr`; `None` draws the contour black.
    pub contour_color: Option<ResolvedColor>,
    pub material: a::PresetMaterialType,
    /// `a:extrusionClr`; `None` takes the shape's fill colour.
    pub extrusion_color: Option<ResolvedColor>,
}

impl Default for ShapeSpec {
    fn default() -> Self {
        Self {
            bevel_top: None,
            bevel_bottom: None,
            extrusion: 0.0,
            lift: 0.0,
            contour_width: 0.0,
            contour_color: None,
            material: a::PresetMaterialType::WarmMatte,
            extrusion_color: None,
        }
    }
}

/// A shape's 3D scene and its own 3D format.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThreeD {
    pub scene: SceneSpec,
    pub(crate) shape: ShapeSpec,
    /// Where the shape stands in the scene: lifted by its `@z`, flipped
    /// by its frame, set where a group's scene holds it.
    pub(crate) placing: Placing,
}

/// The 3D format the properties of `shape` give; `None` without an
/// `a:scene3d`, which draws the shape flat whatever its `a:sp3d` says
/// (PowerPoint drew a bevel with no scene as the plain shape).
pub fn read(paints: &Paints<'_>, shape: &AppliedShape<'_>) -> Result<Option<ThreeD>, RenderError> {
    let Some(scene) = &shape.scene else {
        return Ok(None);
    };
    let solid = solid_of(paints, shape)?;
    let placing = Placing {
        lift: solid.lift,
        ..Placing::default()
    };
    Ok(Some(ThreeD {
        scene: scene_spec(scene.value),
        shape: solid,
        placing,
    }))
}

/// The `a:sp3d` the properties of `shape` give, its theme's in the colour of
/// the reference that names it.
fn solid_of(paints: &Paints<'_>, shape: &AppliedShape<'_>) -> Result<ShapeSpec, RenderError> {
    match shape.solid.as_ref().map(|solid| solid.value) {
        Some(solid) => shape_spec(
            paints,
            solid.value,
            solid.placeholder_color.map(SchemaColor::from),
        ),
        None => Ok(ShapeSpec::default()),
    }
}

/// The 3D format the properties of `shape` give inside a group's 3D scene:
/// the group's scene in place of any the shape states, and the shape's own
/// `a:sp3d`, placed by `placing` (whose lift the shape's `@z` sets).
/// PowerPoint 16.114 drew a group's children through the group's camera
/// whatever scene a child stated, a child without `a:sp3d` as a face of no
/// depth (`testing/powerpoint-probes/three-d-placement`, `group`).
pub(crate) fn read_in_scene(
    paints: &Paints<'_>,
    shape: &AppliedShape<'_>,
    scene: &SceneSpec,
    placing: Placing,
) -> Result<ThreeD, RenderError> {
    let solid = solid_of(paints, shape)?;
    let placing = Placing {
        lift: solid.lift,
        ..placing
    };
    Ok(ThreeD {
        scene: scene.clone(),
        shape: solid,
        placing,
    })
}

fn rotation(rot: &a::SphereCoords) -> Rotation {
    Rotation {
        lat: degrees(rot.lat),
        lon: degrees(rot.lon),
        rev: degrees(rot.rev),
    }
}

pub fn scene_spec(scene: &a::Scene3D) -> SceneSpec {
    let camera = scene.camera.as_deref();
    let rig = scene.light_rig.as_deref();
    let default = SceneSpec::default();
    SceneSpec {
        camera: match camera.and_then(|c| c.prst.clone()) {
            Some(a::PresetCameraType::Unknown(_)) | None => default.camera,
            Some(known) => known,
        },
        rig: match rig.and_then(|r| r.rig.clone()) {
            Some(a::LightRigType::Unknown(_)) | None => default.rig,
            Some(known) => known,
        },
        direction: match rig.and_then(|r| r.dir.clone()) {
            Some(a::LightRigDirection::Unknown(_)) | None => default.direction,
            Some(known) => known,
        },
        rotation: camera.and_then(|c| c.rot.as_deref()).map(rotation),
        fov: camera.and_then(|c| c.fov).map(|f| degrees(Some(f))),
        rig_rotation: rig.and_then(|r| r.rot.as_deref()).map(rotation),
        zoom: fraction(camera.and_then(|c| c.zoom), 1.0),
        backdrop: scene.backdrop.as_deref().map(backdrop),
    }
}

fn backdrop(b: &a::Backdrop) -> Backdrop {
    let point =
        |p: Option<&a::Point3D>| p.map_or([0.0; 3], |p| [emu_px(p.x), emu_px(p.y), emu_px(p.z)]);
    let vector = |v: Option<&a::Vector3D>, default: [f64; 3]| {
        v.map_or(default, |v| [emu_px(v.dx), emu_px(v.dy), emu_px(v.dz)])
    };
    Backdrop {
        anchor: point(b.anchor.as_deref()),
        norm: vector(b.norm.as_deref(), [0.0, 0.0, 1.0]),
        up: vector(b.up.as_deref(), [0.0, 1.0, 0.0]),
    }
}

pub(crate) fn bevel(b: &a::Bevel) -> BevelSpec {
    let default = BevelSpec::default();
    BevelSpec {
        preset: match &b.prst {
            Some(a::BevelPresetType::Unknown(_)) | None => default.preset,
            Some(known) => known.clone(),
        },
        width: b.w.map_or(default.width, |w| px(w.0)),
        height: b.h.map_or(default.height, |h| px(h.0)),
    }
}

/// The values `sp3d` states, a `phClr` standing for `placeholder`.
pub(crate) fn shape_spec(
    paints: &Paints<'_>,
    sp3d: &a::Shape3D,
    placeholder: Option<SchemaColor<'_>>,
) -> Result<ShapeSpec, RenderError> {
    let colour = |stated: Option<&a::Color>| {
        stated
            .and_then(SchemaColor::of)
            .map(|color| paints.palette.resolve_with(color, placeholder))
            .transpose()
    };
    Ok(ShapeSpec {
        bevel_top: sp3d.bevel_t.as_deref().map(bevel),
        bevel_bottom: sp3d.bevel_b.as_deref().map(bevel),
        extrusion: emu_px(sp3d.extrusion_h),
        lift: emu_px(sp3d.z),
        contour_width: emu_px(sp3d.contour_w),
        contour_color: colour(sp3d.contour_clr.as_deref())?,
        material: match &sp3d.prst_material {
            Some(a::PresetMaterialType::Unknown(_)) | None => a::PresetMaterialType::WarmMatte,
            Some(known) => known.clone(),
        },
        extrusion_color: colour(sp3d.extrusion_clr.as_deref())?,
    })
}

/// A table cell's `a:cell3D` as a 3D format: its bevel on top, lit by its
/// `a:lightRig` (from the top where it names no side) and seen straight on,
/// a cell having no `a:scene3d` of its own. `own` is true for the cell's own
/// `a:tcPr`, whose `@prstMaterial` is drawn; a table style's is drawn as
/// `warmMatte` whatever it names, as PowerPoint draws it (SlideGlance 1's
/// `cell_three_d`: a style naming metal, plastic, warmMatte or none drew the
/// same pixels, while metal on the cell's own `a:tcPr` drew as a metal shape
/// does). A token the schema does not name reads as the default, as on a
/// shape.
pub fn of_cell(cell: &a::Cell3D, own: bool) -> ThreeD {
    let material = match &cell.prst_material {
        Some(a::PresetMaterialType::Unknown(_)) | None => a::PresetMaterialType::WarmMatte,
        Some(m) if own => m.clone(),
        Some(_) => a::PresetMaterialType::WarmMatte,
    };
    let default = SceneSpec::default();
    let rig = cell.light_rig.as_deref();
    let scene = SceneSpec {
        rig: match rig.and_then(|r| r.rig.clone()) {
            Some(a::LightRigType::Unknown(_)) | None => default.rig,
            Some(r) => r,
        },
        direction: match rig.and_then(|r| r.dir.clone()) {
            Some(a::LightRigDirection::Unknown(_)) | None => default.direction,
            Some(d) => d,
        },
        rig_rotation: rig.and_then(|r| r.rot.as_deref()).map(rotation),
        ..default
    };
    ThreeD {
        scene,
        shape: ShapeSpec {
            bevel_top: cell.bevel.as_deref().map(bevel),
            material,
            ..ShapeSpec::default()
        },
        placing: Placing::default(),
    }
}
