//! What a model's triangles show: their corners, their materials and textures, and the light on
//! them.

use super::asset::{AlphaMode, Material, TexRef};
use super::environment::Environment;
use super::math::V3;
use super::pose::Posed;
use super::raster::Shader;
use super::scene::Scene;
use super::shade::{self, Surface, display, linear_of_srgb};
use super::textures::{Texture, Wrap};

/// A corner of a triangle in the scene, for the shader.
pub(super) struct Corner {
    pos: V3,
    normal: Option<V3>,
    uv: [[f64; 2]; 2],
    colour: [f64; 4],
}

impl Posed<'_> {
    /// The vertices of triangle `t`, as wound in the scene.
    pub(super) fn wound(&self, t: usize) -> [usize; 3] {
        let mut idx = self.primitive.triangles[t].map(|i| i as usize);
        if self.mirrored {
            idx.swap(1, 2);
        }
        idx
    }

    /// The corner at vertex `i`.
    fn corner(&self, i: usize) -> Corner {
        let primitive = self.primitive;
        Corner {
            pos: self.vertices[i].pos,
            normal: self.vertices[i].normal,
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
        }
    }
}

/// The flat normal of the triangle `of`, as wound in the scene; `None` for one of no area.
pub(super) fn flat_normal(of: [V3; 3]) -> Option<V3> {
    (of[1] - of[0]).cross(of[2] - of[0]).normalized()
}

/// Everything the shader reads. A triangle's corners are gathered where it is shaded, so that a
/// triangle drawn takes two numbers here.
pub(super) struct SceneShader<'a> {
    pub posed: &'a [Posed<'a>],
    /// The posed primitive each drawn triangle is of, and which of its triangles it is.
    pub drawn: Vec<(u32, u32)>,
    /// What each posed primitive is made of.
    pub materials: Vec<&'a Material>,
    pub textures: &'a [Option<Texture>],
    pub scene: &'a Scene,
    pub eye: Eye,
    pub env: &'a Environment,
}

/// Where the viewer is: a point for a perspective camera, a direction for an orthographic one.
#[derive(Clone, Copy)]
pub(super) enum Eye {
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

/// A triangle as the shader reads it.
pub(super) struct Face<'a> {
    corners: [Corner; 3],
    /// Its flat normal, as wound in the scene.
    flat: V3,
    material: &'a Material,
}

impl<'a> Shader for SceneShader<'a> {
    type Face = Face<'a>;

    fn face(&self, index: usize) -> Face<'a> {
        let (of, t) = self.drawn[index];
        let posed = &self.posed[of as usize];
        let corners = posed.wound(t as usize).map(|i| posed.corner(i));
        Face {
            flat: flat_normal([corners[0].pos, corners[1].pos, corners[2].pos]).unwrap_or(V3::ZERO),
            corners,
            material: self.materials[of as usize],
        }
    }

    fn shade(&self, of: &Face<'a>, b: [f64; 3], front: bool) -> Option<[f64; 4]> {
        let corners = &of.corners;
        let mat = of.material;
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
        let face = of.flat;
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
