//! The lit colour of a surface: the rig's lights from Office's table
//! through the material's row, and the back of a shape by the
//! [`LightRow`] measured for it.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::schema::{a::LightRigDirection, a::LightRigType, a::PresetMaterialType};

use super::camera::rotation;
use super::spec::Rotation;
use super::table::{self, GlanceRow, LightRow, MaterialRow, Rig, TintRow};

/// A direction in the shape's space: `x` to the right, `y` down, `z`
/// toward the viewer.
pub(crate) type Vec3 = [f64; 3];

/// The scalar product of two directions.
#[must_use]
pub(crate) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The direction an azimuth and an elevation, in degrees, point along.
fn toward(azimuth: f64, elevation: f64) -> Vec3 {
    let (az, el) = (azimuth.to_radians(), elevation.to_radians());
    [
        libm::cos(el) * libm::cos(az),
        libm::cos(el) * libm::sin(az),
        libm::sin(el),
    ]
}

/// Straight toward the viewer of a face seen straight on.
const FRONT: Vec3 = [0.0, 0.0, 1.0];

/// Where a specular lobe peaks for a surface seen from `view`: its light
/// is the one whose reflection about `peak` reaches an eye straight in
/// front, the direction a lobe was measured from, and the peak moves to
/// halfway between that light and `view`. A face seen straight on keeps
/// the measured peak. Measured: a `balanced` back face seen from `lon`
/// 210 drew (52, 72, 110) where it drew (31, 51, 89) from 180, which
/// this gives as (50, 71, 108).
fn half_vector(peak: Vec3, view: Vec3) -> Vec3 {
    let reach = 2.0 * dot(peak, FRONT);
    // A lobe peaking below the face's plane, which only a back row
    // holds, reflects no light toward the front and stays where it was
    // measured.
    if reach <= 0.0 {
        return peak;
    }
    let light = [
        reach * peak[0] - FRONT[0],
        reach * peak[1] - FRONT[1],
        reach * peak[2] - FRONT[2],
    ];
    let half = [light[0] + view[0], light[1] + view[1], light[2] + view[2]];
    let len = dot(half, half).sqrt();
    if len <= 1e-9 {
        return peak;
    }
    [half[0] / len, half[1] / len, half[2] / len]
}

/// A rig lighting a material from one direction.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lighting {
    rig: &'static Rig,
    material: &'static MaterialRow,
    back: &'static LightRow,
    back_tint: Option<&'static TintRow>,
    back_glance: Option<&'static GlanceRow>,
    /// What turns every light from where its row measured it: the rig's
    /// direction about the view axis, or the rig's own rotation.
    frame: [Vec3; 3],
}

/// A turn applied to the lights of a row measured in the back's mirrored
/// space ([`Lighting::shade_back`]): the rig's turn seen through the
/// face's plane, `z` toward the back.
fn mirrored_turn(m: &[Vec3; 3]) -> [Vec3; 3] {
    let sign = [1.0, 1.0, -1.0];
    let mut out = *m;
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell *= sign[i] * sign[j];
        }
    }
    out
}

/// The numbers a lit colour is made of for one surface direction:
/// `channel * gain + added` for red, green and blue, in 8-bit channel
/// units, at an opacity of `alpha`. The three are equal unless the rig's
/// lights are coloured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shade {
    /// What the surface multiplies each channel by.
    pub gain: [f64; 3],
    /// What it adds to each channel.
    pub added: [f64; 3],
    /// How much of what lies behind it the surface covers: below 1 for
    /// a translucent material.
    pub alpha: f64,
}

impl Shade {
    /// Whether the surface shows what lies behind it.
    #[must_use]
    pub(crate) fn translucent(&self) -> bool {
        self.alpha < 1.0
    }

    /// This shade, which gives a colour as it shows over white, as the
    /// colour under an opacity of `alpha` that shows the same over white:
    /// `fill * gain + added = alpha * shown + 255 (1 - alpha)`. A row
    /// fitted on what a translucent surface showed over a white page is
    /// a fit of what it shows premultiplied, so this is that row under
    /// the opacity law, and over anything but white the page shows
    /// through it.
    #[must_use]
    pub(crate) fn under(self, alpha: f64) -> Self {
        let clear = 255.0 * (1.0 - alpha);
        Self {
            gain: self.gain.map(|g| g / alpha),
            added: self.added.map(|a| (a - clear) / alpha),
            alpha: self.alpha * alpha,
        }
    }

    /// `colour` lit by this shade, its alpha times the shade's.
    #[must_use]
    pub(crate) fn apply(self, colour: ResolvedColor) -> ResolvedColor {
        let channel = |c: u8, k: usize| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                f64::from(c)
                    .mul_add(self.gain[k], self.added[k])
                    .round()
                    .clamp(0.0, 255.0) as u8
            }
        };
        ResolvedColor::new(
            Rgb::new(
                channel(colour.rgb.r, 0),
                channel(colour.rgb.g, 1),
                channel(colour.rgb.b, 2),
            ),
            colour.alpha * self.alpha,
        )
    }
}

impl Lighting {
    /// The lighting a rig, its direction and a material give.
    #[must_use]
    pub(crate) fn new(
        rig: &LightRigType,
        direction: &LightRigDirection,
        material: &PresetMaterialType,
    ) -> Self {
        let row = table::material_of(material);
        let material = &table::lit_as(material);
        let (back, _) = table::back_light(rig, material);
        Self {
            rig: table::rig_of(rig),
            material: row,
            back,
            back_tint: table::back_tint_of(&back.rig, &back.material),
            back_glance: table::back_glance_of(rig, material),
            frame: about_view(table::direction_turn(direction)),
        }
    }

    /// This lighting with its rig turned by `a:lightRig/a:rot`, which
    /// replaces the rig's direction: PowerPoint drew a turned rig the same
    /// under `t` and `r`, and `rev` 90 as the direction `r`. Every light of
    /// the rig turns by the rotation's inverse: `threePt`, `flat` and
    /// `sunset` discs under six rotations (document `rigrot3`) are as near
    /// PowerPoint's as unturned, `threePt` / `warmMatte` 1.06 levels off
    /// where it is 0.94 unturned. A back row's lobe turns through the
    /// light it reflects toward an eye straight in front.
    #[must_use]
    pub(crate) fn turned(mut self, rot: Option<&Rotation>) -> Self {
        if let Some(rot) = rot {
            let r = rotation(rot);
            self.frame = [
                [r[0][0], r[1][0], r[2][0]],
                [r[0][1], r[1][1], r[2][1]],
                [r[0][2], r[1][2], r[2][2]],
            ];
        }
        self
    }

    /// This lighting for a face with nothing behind it (a shape with no
    /// extrusion and no bevel), which PowerPoint lights by a row of its
    /// own for some materials: #808080 `powder` straight on drew 180 with
    /// no depth and 246 with any depth from 1 pt to 72 pt.
    #[must_use]
    pub(crate) fn without_depth(mut self) -> Self {
        if let Some(row) = table::sheet_of(&self.material.material) {
            self.material = row;
        }
        self
    }

    /// Whether the material is translucent, so the surfaces behind a
    /// near one show through it.
    #[must_use]
    pub(crate) fn translucent(&self) -> bool {
        self.material.coverage.is_some()
    }

    /// The direction of a light measured at `azimuth` / `elevation`, as
    /// the rig is turned by `m`.
    fn aim(m: &[Vec3; 3], azimuth: f64, elevation: f64) -> Vec3 {
        let v = toward(azimuth, elevation);
        [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
    }

    /// Where a specular lobe measured peaking at `azimuth` / `elevation`
    /// peaks for an eye straight in front, as the rig is turned: its light
    /// (the one whose reflection about the peak reaches that eye) turns,
    /// and the peak is halfway between it and the eye again. A lobe
    /// peaking below the face's plane reflects no light toward the front
    /// and turns as it is.
    fn peak(m: &[Vec3; 3], azimuth: f64, elevation: f64) -> Vec3 {
        let peak = toward(azimuth, elevation);
        let reach = 2.0 * dot(peak, FRONT);
        if reach <= 0.0 {
            return Self::aim(m, azimuth, elevation);
        }
        let light = [
            reach * peak[0] - FRONT[0],
            reach * peak[1] - FRONT[1],
            reach * peak[2] - FRONT[2],
        ];
        let turned = [dot(m[0], light), dot(m[1], light), dot(m[2], light)];
        let half = [
            turned[0] + FRONT[0],
            turned[1] + FRONT[1],
            turned[2] + FRONT[2],
        ];
        let len = dot(half, half).sqrt();
        if len <= 1e-9 {
            return Self::aim(m, azimuth, elevation);
        }
        [half[0] / len, half[1] / len, half[2] / len]
    }

    /// The shade of a surface facing `normal` seen from `view`, the unit
    /// direction toward the eye in the shape's space: the face, its bevel
    /// and the extrusion's sides alike. The fill is mixed with the
    /// material's white; each diffuse light adds `colour * max(0, scale
    /// (n . l) + offset)` to the rig's ambient, each specular light
    /// `colour` through the material's lobes, and the material's edge
    /// mixes the result toward its grey as the surface turns from the eye.
    /// A side is lit as a face is: a `threePt` / `matte` left side drew 74
    /// of #808080 under every camera, which the rig gives as 74.
    #[must_use]
    pub(crate) fn shade_seen(&self, normal: Vec3, view: Vec3) -> Shade {
        let m = self.material;
        let mut diffuse = self.rig.ambient;
        let mut lobes = [0.0; 3];
        for light in &self.rig.lights {
            if !light.diffuse && !light.specular {
                continue;
            }
            let l = turn(&self.frame, table::toward_light(light.direction));
            let along = dot(normal, l);
            if light.diffuse {
                let lit = light.scale.mul_add(along, light.offset).max(0.0);
                for (d, c) in diffuse.iter_mut().zip(light.colour) {
                    *d = c.mul_add(lit, *d);
                }
            }
            if light.specular {
                let facing = if m.half_vector {
                    let half = [l[0] + view[0], l[1] + view[1], l[2] + view[2]];
                    let len = dot(half, half).sqrt();
                    if len <= 1e-9 {
                        0.0
                    } else {
                        dot(normal, half) / len
                    }
                } else {
                    let r = [
                        2.0 * along * normal[0] - l[0],
                        2.0 * along * normal[1] - l[1],
                        2.0 * along * normal[2] - l[2],
                    ];
                    dot(r, view)
                }
                .max(0.0);
                let lit: f64 = m
                    .lobes
                    .iter()
                    .map(|lobe| lobe.strength * libm::pow(facing, lobe.exponent))
                    .sum();
                for (s, c) in lobes.iter_mut().zip(light.colour) {
                    *s = c.mul_add(lit, *s);
                }
            }
        }
        let facing = dot(normal, view);
        let grazing = 1.0 - facing.clamp(0.0, 1.0);
        let mix = m
            .edge
            .rise
            .mul_add(libm::pow(grazing, m.edge.power), m.edge.base)
            .clamp(0.0, 1.0);
        let kept = 1.0 - mix;
        // A translucent material's lobes are added over its opacity, past
        // its edge: the colour under it takes them divided by it.
        let (alpha, lobe_scale) = m.coverage.map_or((1.0, kept), |c| {
            let alpha = c.at(facing);
            (alpha, 1.0 / alpha)
        });
        let lit = diffuse.map(|d| kept * m.diffuse.mul_add(d, m.ambient));
        let mut added = lobes.map(|s| lobe_scale.mul_add(s, mix * m.edge.toward));
        for (sum, lit) in added.iter_mut().zip(lit) {
            *sum = (255.0 * m.white).mul_add(lit, *sum);
        }
        Shade {
            gain: lit.map(|l| l * (1.0 - m.white)),
            added,
            alpha,
        }
    }

    /// The shade a row gives a surface seen from `view`, with the glance
    /// row's lobes added where the pair has one. A glance row that holds
    /// the row's own lobes at their straight-on peaks draws them as if
    /// seen straight on; one that lets them follow the eye draws them as
    /// seen. Either way the glance lobes add nothing to a surface seen
    /// straight on.
    fn glanced(
        frame: &[Vec3; 3],
        row: &LightRow,
        tint: Option<&TintRow>,
        glance: Option<&GlanceRow>,
        normal: Vec3,
        view: Vec3,
    ) -> Shade {
        let Some(glance) = glance else {
            return Self::shade_by(frame, row, tint, normal, view);
        };
        let mut shade = Self::shade_by(
            frame,
            row,
            tint,
            normal,
            if glance.follow { view } else { FRONT },
        );
        let off_axis = (1.0 - view[2]).max(0.0);
        if off_axis <= 0.0 {
            return shade;
        }
        let (added, gain) = glance
            .lobes
            .iter()
            .map(|lobe| {
                let light = Self::aim(frame, lobe.azimuth, lobe.elevation);
                let half = [light[0] + view[0], light[1] + view[1], light[2] + view[2]];
                let len = dot(half, half).sqrt();
                if len <= 1e-9 {
                    return (0.0, 0.0);
                }
                let facing = (dot(normal, half) / len).max(0.0);
                let shape = libm::pow(off_axis, lobe.bend) * libm::pow(facing, lobe.exponent);
                (lobe.strength * shape, lobe.gain * shape)
            })
            .fold((0.0, 0.0), |(a, g), (da, dg)| (a + da, g + dg));
        for channel in &mut shade.added {
            *channel += added;
        }
        for channel in &mut shade.gain {
            *channel += gain;
        }
        shade
    }

    /// The shade of a back surface: the back face or its bottom bevel,
    /// given by `mirrored`, its normal reflected through the face's plane
    /// (`z` toward the back). PowerPoint lights the back of a shape with
    /// lights of its own, which a front row's lights above the face never
    /// reach: a back face drew 0.41 of its colour under `soft` and 0.12
    /// under `flood`, and its colour under `flat`. A coloured rig's back
    /// lights are coloured too: `sunrise` warms a back face as it warms a
    /// front one.
    /// `view` is the direction toward the eye, mirrored the same way. A
    /// turned rig turns the back lights as seen through the face: a
    /// `threePt` back face under a rig turned by `lat` 30 drew within 4.2
    /// levels on average over 25 views where the turn applied as it is
    /// drew 82.2 off.
    #[must_use]
    pub(crate) fn shade_back(&self, mirrored: Vec3, view: Vec3) -> Shade {
        let shade = Self::glanced(
            &mirrored_turn(&self.frame),
            self.back,
            self.back_tint,
            self.back_glance,
            mirrored,
            view,
        );
        match self.material.coverage {
            Some(coverage) => shade.under(coverage.at(dot(mirrored, view))),
            None => shade,
        }
    }

    /// The shade of an extrusion's side facing `normal` (in the face's
    /// plane) seen from `view`.
    #[must_use]
    pub(crate) fn shade_side(&self, normal: Vec3, view: Vec3) -> Shade {
        self.shade_seen(normal, view)
    }

    fn shade_by(
        frame: &[Vec3; 3],
        row: &LightRow,
        tint: Option<&TintRow>,
        normal: Vec3,
        view: Vec3,
    ) -> Shade {
        let diffuse = row
            .diffuse
            .map(|light| dot(normal, Self::aim(frame, light.azimuth, light.elevation)).max(0.0));
        let specular = row.specular.map(|lobe| {
            let peak = Self::peak(frame, lobe.azimuth, lobe.elevation);
            libm::pow(dot(normal, half_vector(peak, view)).max(0.0), lobe.exponent)
        });
        let strengths: [[f64; 6]; 3] = tint.map_or_else(
            || {
                let [d1, d2, d3] = row.diffuse.map(|l| l.strength);
                let [s1, s2] = row.specular.map(|l| l.strength);
                [[row.ambient, d1, d2, d3, s1, s2]; 3]
            },
            |tint| tint.channels,
        );
        let gain =
            strengths.map(|c| c[0] + c[1] * diffuse[0] + c[2] * diffuse[1] + c[3] * diffuse[2]);
        let added = strengths.map(|c| c[4] * specular[0] + c[5] * specular[1]);
        Shade {
            gain,
            added,
            alpha: 1.0,
        }
    }
}

/// `v` turned by `m`.
fn turn(m: &[Vec3; 3], v: Vec3) -> Vec3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// The turn about the view axis by `degrees`, the way a rig's direction
/// turns its lights' azimuths.
fn about_view(degrees: f64) -> [Vec3; 3] {
    let (sin, cos) = (
        libm::sin(degrees.to_radians()),
        libm::cos(degrees.to_radians()),
    );
    [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]]
}

#[cfg(test)]
mod tests;
