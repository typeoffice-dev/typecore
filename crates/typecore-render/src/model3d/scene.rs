//! `am3d:model3d` read into the scene a model is drawn in: its camera, its placement in the
//! scene, its viewport and its lights, in metres and radians.
//!
//! The scene's lengths are EMU at 36,000,000 to the metre (camera, lights, `preTrans`,
//! `postTrans`), measured in PowerPoint 16.114 (`testing/powerpoint-probes/model3d`).

use typecore_model::resolve::SchemaColor;
use typecore_model::schema::{a, am3d};
use typecore_ooxml::value::Percent;

use super::math::{M4, Quat, V3};
use super::shade::linear_of_srgb;
use crate::error::RenderError;
use crate::spec::Paints;

/// EMU in one metre of a model's scene.
pub(crate) const EMU_PER_METRE: f64 = 36_000_000.0;

/// How many of a model's lights PowerPoint 16.114 lights it with: a third point light changed no pixel
/// of a sphere or a box wherever it stood and however strong it was, and of three lights of any kinds
/// the first two alone lit a sphere (`testing/powerpoint-probes/model3d`, `rows-several-lights` and
/// `rows-light-kinds`). Every model PowerPoint inserts states three.
const LIGHTS: usize = 2;

/// How the camera maps the scene onto the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Projection {
    /// The full angle the viewport's side spans, in radians.
    Perspective { fov: f64 },
    /// The metres the viewport's side spans.
    Orthographic { size: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    pub pos: V3,
    pub look_at: V3,
    pub up: V3,
    pub projection: Projection,
}

impl Camera {
    /// The scene to the camera's space: x right, y up, the camera looking down -z.
    pub(crate) fn view(&self) -> Option<M4> {
        let back = (self.pos - self.look_at).normalized()?;
        let right = self.up.cross(back).normalized()?;
        let up = back.cross(right);
        let rotate = M4([
            [right.x, right.y, right.z, 0.0],
            [up.x, up.y, up.z, 0.0],
            [back.x, back.y, back.z, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        Some(rotate.then(M4::translate(-self.pos)))
    }
}

/// Where the model's own units sit in the scene (`am3d:trans`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement {
    pub metres_per_unit: f64,
    /// In metres, after the metre scale.
    pub pre: V3,
    pub scale: V3,
    /// `ax`, `ay`, `az` in radians.
    pub turn: V3,
    /// In metres.
    pub post: V3,
}

impl Placement {
    /// The model's units to the scene: the metre scale, `preTrans`, the per-axis scale, the
    /// turn, then `postTrans`, in the order PowerPoint's pictures show (`model3d` geo probes: `preTrans` 9,000,000 EMU moved a model a quarter
    /// metre at 1 and at 2 metres per unit).
    pub(crate) fn matrix(&self) -> M4 {
        M4::translate(self.post)
            .then(M4::rotate(turn_quat(self.turn)))
            .then(M4::scale(self.scale))
            .then(M4::translate(self.pre))
            .then(M4::scale(V3::new(
                self.metres_per_unit,
                self.metres_per_unit,
                self.metres_per_unit,
            )))
    }
}

/// The turn of `am3d:rot`: about x, then y, then z, each about the scene's fixed axes.
pub(crate) fn turn_quat(turn: V3) -> Quat {
    let x = Quat::about(V3::new(1.0, 0.0, 0.0), turn.x);
    let y = Quat::about(V3::new(0.0, 1.0, 0.0), turn.y);
    let z = Quat::about(V3::new(0.0, 0.0, 1.0), turn.z);
    z.then(y).then(x)
}

/// The part of the frame a model is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Viewport {
    /// A square `size` EMU across, centred on the frame (`am3d:objViewport`).
    Object { size: i64 },
    /// The frame itself (`am3d:winViewport`).
    Window,
}

/// One light of a scene, in linear RGB already scaled by its intensity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Light {
    /// Intensity over the squared distance, from a sphere `radius` metres across its half.
    Point { pos: V3, radiance: V3, radius: f64 },
    /// A point light narrowed to a cone about `dir` (towards where it shines).
    Spot {
        pos: V3,
        dir: V3,
        radiance: V3,
        radius: f64,
        cos_half: f64,
    },
    /// Light from the direction `towards` (pointing at the light) of an angular `size` in degrees
    /// (`am3d:dirLight/@angularRad`).
    Directional {
        towards: V3,
        radiance: V3,
        size: f64,
    },
}

/// A model's scene.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Scene {
    pub camera: Camera,
    pub placement: Placement,
    pub viewport: Viewport,
    /// The ambient light's colour times its illuminance: what the environment is scaled by.
    pub ambient: V3,
    pub lights: Vec<Light>,
}

fn metres(p: Option<&a::Point3D>) -> V3 {
    p.map_or(V3::ZERO, |p| {
        V3::new(
            p.x.map_or(0.0, |v| v.0 as f64),
            p.y.map_or(0.0, |v| v.0 as f64),
            p.z.map_or(0.0, |v| v.0 as f64),
        ) * (1.0 / EMU_PER_METRE)
    })
}

/// A light's radius (`am3d:ptLight/@rad`, `am3d:spotLight/@rad`) in metres.
fn radius(rad: Option<i64>) -> f64 {
    rad.unwrap_or(0).max(0) as f64 / EMU_PER_METRE
}

fn vector(v: Option<&a::Vector3D>) -> V3 {
    v.map_or(V3::ZERO, |v| {
        V3::new(
            v.dx.map_or(0.0, |d| d.0 as f64),
            v.dy.map_or(0.0, |d| d.0 as f64),
            v.dz.map_or(0.0, |d| d.0 as f64),
        ) * (1.0 / EMU_PER_METRE)
    })
}

fn ratio(r: Option<&am3d::PositiveRatio>, default: f64) -> f64 {
    match r {
        Some(am3d::PositiveRatio {
            n: Some(n),
            d: Some(d),
            ..
        }) if *d != 0 => *n as f64 / *d as f64,
        _ => default,
    }
}

fn a_ratio(r: Option<&a::Ratio>) -> f64 {
    match r {
        Some(a::Ratio {
            n: Some(n),
            d: Some(d),
            ..
        }) if *d != 0 => *n as f64 / *d as f64,
        _ => 1.0,
    }
}

/// A schema angle (60,000ths of a degree) in degrees.
fn degrees(angle: i64) -> f64 {
    angle as f64 / 60_000.0
}

/// A schema angle in radians.
fn radians(angle: i64) -> f64 {
    degrees(angle).to_radians()
}

/// A light's colour in linear RGB: an `a:scrgbClr` without transforms as written, any other
/// colour resolved and taken out of sRGB.
fn colour(paints: &Paints<'_>, c: Option<&a::Color>) -> Result<V3, RenderError> {
    if let Some(a::ColorChoiceChoice::ScrgbClr(s)) = c.and_then(|c| c.choice.as_ref())
        && s.choice.is_empty()
    {
        let part = |p: Option<Percent>| p.map_or(0.0, |p| p.0 as f64 / 100_000.0);
        return Ok(V3::new(part(s.r), part(s.g), part(s.b)));
    }
    match c.and_then(SchemaColor::of) {
        Some(color) => {
            let rgb = paints.palette.resolve(color)?.rgb;
            Ok(V3::new(
                linear_of_srgb(f64::from(rgb.r) / 255.0),
                linear_of_srgb(f64::from(rgb.g) / 255.0),
                linear_of_srgb(f64::from(rgb.b) / 255.0),
            ))
        }
        None => Ok(V3::new(1.0, 1.0, 1.0)),
    }
}

/// The lights that light a model stating `stated`: the first [`LIGHTS`] of them, whatever their
/// kinds. One turned off or giving no light is counted and lights nothing, and one of no known kind
/// (`am3d:unkLight`) is not counted.
fn lights(
    paints: &Paints<'_>,
    stated: &[am3d::Model3DChoice2Choice],
) -> Result<Vec<Light>, RenderError> {
    let mut out = Vec::new();
    for light in stated
        .iter()
        .filter(|light| !matches!(light, am3d::Model3DChoice2Choice::UnkLight(_)))
        .take(LIGHTS)
    {
        out.extend(light_of(paints, light)?);
    }
    Ok(out)
}

/// What `light` lights a model with; `None` for one turned off, of no direction or of no known kind.
fn light_of(
    paints: &Paints<'_>,
    light: &am3d::Model3DChoice2Choice,
) -> Result<Option<Light>, RenderError> {
    let light = match light {
        am3d::Model3DChoice2Choice::PtLight(l) if l.enabled != Some(false) => Light::Point {
            pos: metres(l.pos.as_deref()),
            radiance: colour(paints, l.clr.as_deref())? * ratio(l.intensity.as_deref(), 0.0),
            radius: radius(l.rad),
        },
        am3d::Model3DChoice2Choice::SpotLight(l) if l.enabled != Some(false) => {
            let pos = metres(l.pos.as_deref());
            let Some(dir) = (metres(l.look_at.as_deref()) - pos).normalized() else {
                return Ok(None);
            };
            Light::Spot {
                pos,
                dir,
                radiance: colour(paints, l.clr.as_deref())? * ratio(l.intensity.as_deref(), 0.0),
                radius: radius(l.rad),
                cos_half: libm::cos(radians(l.spot_ang.unwrap_or(0)) / 2.0),
            }
        }
        am3d::Model3DChoice2Choice::DirLight(l) if l.enabled != Some(false) => {
            let from = metres(l.pos.as_deref()) - metres(l.look_at.as_deref());
            let Some(towards) = from.normalized() else {
                return Ok(None);
            };
            Light::Directional {
                towards,
                radiance: colour(paints, l.clr.as_deref())? * ratio(l.illuminance.as_deref(), 0.0),
                size: degrees(l.angular_rad.unwrap_or(0)).max(0.0),
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(light))
}

impl Scene {
    /// The scene `model` states; `None` when it lacks its camera, which PowerPoint repairs
    /// the document for rather than drawing (`model3d`, `m3d_bisect`).
    pub(crate) fn read(
        paints: &Paints<'_>,
        model: &am3d::Model3D,
    ) -> Result<Option<Self>, RenderError> {
        let Some(cam) = model.camera.as_deref() else {
            return Ok(None);
        };
        let projection = match &cam.choice {
            Some(am3d::Model3DCameraChoiceChoice::Orthographic(o)) => Projection::Orthographic {
                size: ratio(o.sz.as_deref(), 1.0),
            },
            Some(am3d::Model3DCameraChoiceChoice::Perspective(p)) => Projection::Perspective {
                fov: radians(p.fov.unwrap_or(2_700_000)),
            },
            None => return Ok(None),
        };
        let camera = Camera {
            pos: metres(cam.pos.as_deref()),
            look_at: metres(cam.look_at.as_deref()),
            up: vector(cam.up.as_deref()),
            projection,
        };
        let trans = model.trans.as_deref();
        let rot = trans.and_then(|t| t.rot.as_deref());
        let scale = trans.and_then(|t| t.scale.as_deref());
        let placement = Placement {
            metres_per_unit: ratio(trans.and_then(|t| t.meter_per_model_unit.as_deref()), 1.0),
            pre: vector(trans.and_then(|t| t.pre_trans.as_deref())),
            scale: V3::new(
                a_ratio(scale.and_then(|s| s.sx.as_deref())),
                a_ratio(scale.and_then(|s| s.sy.as_deref())),
                a_ratio(scale.and_then(|s| s.sz.as_deref())),
            ),
            turn: V3::new(
                radians(rot.and_then(|r| r.ax).unwrap_or(0)),
                radians(rot.and_then(|r| r.ay).unwrap_or(0)),
                radians(rot.and_then(|r| r.az).unwrap_or(0)),
            ),
            post: vector(trans.and_then(|t| t.post_trans.as_deref())),
        };
        let viewport = match &model.choice {
            Some(am3d::Model3DChoiceChoice::ObjViewport(v)) => Viewport::Object {
                size: v.viewport_sz.unwrap_or(0),
            },
            Some(am3d::Model3DChoiceChoice::WinViewport(_)) => Viewport::Window,
            None => return Ok(None),
        };
        let ambient = match model.ambient_light.as_deref() {
            Some(l) if l.enabled != Some(false) => {
                colour(paints, l.clr.as_deref())? * ratio(l.illuminance.as_deref(), 0.0)
            }
            _ => V3::ZERO,
        };
        let lights = lights(paints, &model.choice_2)?;
        Ok(Some(Self {
            camera,
            placement,
            viewport,
            ambient,
            lights,
        }))
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::resolve::Palette;

    use super::*;
    use crate::page_pictures::PagePictures;
    use crate::test_support::{Files, xml};

    /// The kinds and the red, green and blue of the lights a model stating `stated` is lit by.
    fn lit_by(stated: &str) -> Vec<(&'static str, [f64; 3])> {
        let files = Files::default();
        let palette = Palette {
            scheme: None,
            map: None,
        };
        let paints = Paints {
            palette: &palette,
            rels: &[],
            resources: &files,
            linked: None,
            pictures: &PagePictures::default(),
        };
        let model: am3d::Model3D = xml(&format!(
            r#"<am3d:model3d xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d">{stated}</am3d:model3d>"#
        ));
        lights(&paints, &model.choice_2)
            .expect("lights")
            .into_iter()
            .map(|light| {
                let (kind, c) = match light {
                    Light::Point { radiance, .. } => ("point", radiance),
                    Light::Spot { radiance, .. } => ("spot", radiance),
                    Light::Directional { radiance, .. } => ("directional", radiance),
                };
                (kind, [c.x, c.y, c.z])
            })
            .collect()
    }

    /// Of a red, a green and a blue light in this order PowerPoint 16.114 lit a sphere by the first
    /// two, a light turned off counted and one of no known kind not
    /// (`testing/powerpoint-probes/model3d`, `rows-light-kinds`).
    #[test]
    fn the_first_two_lights_light_a_model_whatever_their_kinds() {
        const RED: [f64; 3] = [1.0, 0.0, 0.0];
        const GREEN: [f64; 3] = [0.0, 1.0, 0.0];
        const BLUE: [f64; 3] = [0.0, 0.0, 1.0];
        let end = |[r, g, b]: [f64; 3], strength: &str| {
            let part = |v: f64| (v * 100_000.0).round();
            format!(
                r#"<am3d:clr><a:scrgbClr r="{}" g="{}" b="{}"/></am3d:clr><am3d:{strength} n="1" d="1"/><am3d:pos x="36000000" y="0" z="0"/>"#,
                part(r),
                part(g),
                part(b)
            )
        };
        let look = r#"<am3d:lookAt x="0" y="0" z="0"/>"#;
        let point = |on: &str, colour| {
            format!(
                r#"<am3d:ptLight rad="0"{on}>{}</am3d:ptLight>"#,
                end(colour, "intensity")
            )
        };
        let spot = |colour| {
            format!(
                r#"<am3d:spotLight rad="0" spotAng="7200000">{}{look}</am3d:spotLight>"#,
                end(colour, "intensity")
            )
        };
        let directional = |colour| {
            format!(
                r#"<am3d:dirLight angularRad="0">{}{look}</am3d:dirLight>"#,
                end(colour, "illuminance")
            )
        };
        let off = r#" enabled="0""#;
        for (stated, expected) in [
            (
                [point("", RED), point("", GREEN), point("", BLUE)],
                vec![("point", RED), ("point", GREEN)],
            ),
            (
                [spot(RED), directional(GREEN), point("", BLUE)],
                vec![("spot", RED), ("directional", GREEN)],
            ),
            (
                [point(off, RED), point("", GREEN), point("", BLUE)],
                vec![("point", GREEN)],
            ),
            (
                ["<am3d:unkLight/>".into(), point("", GREEN), point("", BLUE)],
                vec![("point", GREEN), ("point", BLUE)],
            ),
        ] {
            assert_eq!(lit_by(&stated.concat()), expected);
        }
    }

    fn close(a: V3, b: V3) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn translations_are_in_metres_whatever_the_metre_scale() {
        // preTrans 9,000,000 EMU moved the model a quarter metre at 2 metres per unit, and
        // postTrans as much (`model3d`, o1-pre-mpu2 and o1-post).
        let p = Placement {
            metres_per_unit: 2.0,
            pre: V3::new(0.25, 0.0, 0.0),
            scale: V3::new(1.0, 1.0, 1.0),
            turn: V3::ZERO,
            post: V3::new(0.25, 0.0, 0.0),
        };
        assert!(close(p.matrix().point(V3::ZERO), V3::new(0.5, 0.0, 0.0)));
    }

    #[test]
    fn the_camera_looks_down_its_minus_z() {
        let cam = Camera {
            pos: V3::new(0.0, 0.0, 2.0),
            look_at: V3::ZERO,
            up: V3::new(0.0, 1.0, 0.0),
            projection: Projection::Orthographic { size: 1.0 },
        };
        let v = cam.view().expect("a view");
        assert!(close(v.point(V3::ZERO), V3::new(0.0, 0.0, -2.0)));
        assert!(close(
            v.point(V3::new(1.0, 0.0, 0.0)),
            V3::new(1.0, 0.0, -2.0)
        ));
    }
}
