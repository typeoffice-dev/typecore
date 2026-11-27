//! A model posed at a moment of one of its animations (or at rest), its vertices carried into
//! the scene: morph targets weighed in, skins bent, node transforms and the model's placement
//! applied.

use super::asset::{Animation, Asset, Interpolation, Local, Path, Primitive};
use super::math::{M4, Quat, V3, turn_normal};

/// A vertex in the scene.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Vertex {
    pub pos: V3,
    pub normal: Option<V3>,
}

/// A primitive's vertices in the scene, with the primitive they came from.
pub(crate) struct Posed<'a> {
    pub primitive: &'a Primitive,
    pub vertices: Vec<Vertex>,
    /// Whether the placement mirrors the primitive, turning its triangles' winding over.
    pub mirrored: bool,
}

/// One node's animated parts, where an animation sets them.
#[derive(Clone, Copy, Default)]
struct Animated {
    t: Option<V3>,
    r: Option<Quat>,
    s: Option<V3>,
}

/// The value channel `c` of `anim` gives at `time`, `width` numbers.
fn sample(c: &super::asset::Channel, time: f64) -> Vec<f64> {
    let w = c.width;
    let keys = c.times.len();
    let value = |k: usize| -> &[f64] {
        match c.interpolation {
            Interpolation::Cubic => &c.values[(k * 3 + 1) * w..(k * 3 + 2) * w],
            _ => &c.values[k * w..(k + 1) * w],
        }
    };
    if keys == 1 || time <= c.times[0] {
        return value(0).to_vec();
    }
    if time >= c.times[keys - 1] {
        return value(keys - 1).to_vec();
    }
    let k = c
        .times
        .partition_point(|t| *t <= time)
        .saturating_sub(1)
        .min(keys - 2);
    let (t0, t1) = (c.times[k], c.times[k + 1]);
    let dt = t1 - t0;
    let u = if dt > 0.0 { (time - t0) / dt } else { 0.0 };
    match c.interpolation {
        Interpolation::Step => value(k).to_vec(),
        Interpolation::Linear => {
            let (a, b) = (value(k), value(k + 1));
            if c.path == Path::Rotation {
                let q = |v: &[f64]| Quat {
                    x: v[0],
                    y: v[1],
                    z: v[2],
                    w: v[3],
                };
                let r = q(a).normalized().slerp(q(b).normalized(), u);
                vec![r.x, r.y, r.z, r.w]
            } else {
                a.iter().zip(b).map(|(x, y)| x + (y - x) * u).collect()
            }
        }
        Interpolation::Cubic => {
            let p0 = value(k);
            let p1 = value(k + 1);
            let m0 = &c.values[(k * 3 + 2) * w..(k * 3 + 3) * w];
            let m1 = &c.values[((k + 1) * 3) * w..((k + 1) * 3 + 1) * w];
            let (u2, u3) = (u * u, u * u * u);
            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
            let h10 = u3 - 2.0 * u2 + u;
            let h01 = -2.0 * u3 + 3.0 * u2;
            let h11 = u3 - u2;
            (0..w)
                .map(|i| h00 * p0[i] + h10 * dt * m0[i] + h01 * p1[i] + h11 * dt * m1[i])
                .collect()
        }
    }
}

/// Every node's transform to the model's root at `time` of `anim` (`None` for the rest pose),
/// and every node's morph weights.
fn globals(asset: &Asset, anim: Option<(&Animation, f64)>) -> (Vec<M4>, Vec<Vec<f64>>) {
    let n = asset.nodes.len();
    let mut animated = vec![Animated::default(); n];
    let mut weights: Vec<Vec<f64>> = asset.nodes.iter().map(|nd| nd.weights.clone()).collect();
    if let Some((anim, time)) = anim {
        for c in &anim.channels {
            if c.node >= n {
                continue;
            }
            let v = sample(c, time);
            match c.path {
                Path::Translation => animated[c.node].t = Some(V3::new(v[0], v[1], v[2])),
                Path::Scale => animated[c.node].s = Some(V3::new(v[0], v[1], v[2])),
                Path::Rotation => {
                    animated[c.node].r = Some(
                        Quat {
                            x: v[0],
                            y: v[1],
                            z: v[2],
                            w: v[3],
                        }
                        .normalized(),
                    );
                }
                Path::Weights => weights[c.node] = v,
            }
        }
    }
    let local = |i: usize| -> M4 {
        let a = animated[i];
        match asset.nodes[i].local {
            Local::Matrix(m) if a.t.is_none() && a.r.is_none() && a.s.is_none() => m,
            Local::Matrix(_) => M4::trs(
                a.t.unwrap_or(V3::ZERO),
                a.r.unwrap_or(Quat::IDENTITY),
                a.s.unwrap_or(V3::new(1.0, 1.0, 1.0)),
            ),
            Local::Trs { t, r, s } => M4::trs(a.t.unwrap_or(t), a.r.unwrap_or(r), a.s.unwrap_or(s)),
        }
    };
    let mut global = vec![M4::IDENTITY; n];
    let mut seen = vec![false; n];
    let mut stack: Vec<(usize, M4)> = asset
        .roots
        .iter()
        .rev()
        .map(|&r| (r, M4::IDENTITY))
        .collect();
    while let Some((i, parent)) = stack.pop() {
        if i >= n || seen[i] {
            continue;
        }
        seen[i] = true;
        let g = parent.then(local(i));
        global[i] = g;
        for &c in asset.nodes[i].children.iter().rev() {
            stack.push((c, g));
        }
    }
    (global, weights)
}

/// The nodes of the drawn scene that carry a mesh, each once, in the scene's order.
fn mesh_nodes(asset: &Asset) -> Vec<usize> {
    let n = asset.nodes.len();
    let mut out = Vec::new();
    let mut seen = vec![false; n];
    let mut stack: Vec<usize> = asset.roots.iter().rev().copied().collect();
    while let Some(i) = stack.pop() {
        if i >= n || seen[i] {
            continue;
        }
        seen[i] = true;
        if asset.nodes[i].mesh.is_some() {
            out.push(i);
        }
        stack.extend(asset.nodes[i].children.iter().rev());
    }
    out
}

/// The most triangles a model draws, every instance of a mesh counted: past it the model is
/// refused, so a small file whose nodes repeat one mesh cannot ask for unbounded work.
pub(crate) const MAX_DRAWN_TRIANGLES: usize = 4_000_000;

/// The most vertices a model poses, every instance counted.
pub(crate) const MAX_DRAWN_VERTICES: usize = 8_000_000;

/// Whether every mesh instance of the drawn scene together stays within
/// [`MAX_DRAWN_TRIANGLES`] and [`MAX_DRAWN_VERTICES`].
pub(crate) fn within_budget(asset: &Asset) -> bool {
    let (mut triangles, mut vertices) = (0usize, 0usize);
    for node in mesh_nodes(asset) {
        let Some(prims) = asset.nodes[node].mesh.and_then(|m| asset.meshes.get(m)) else {
            continue;
        };
        for p in prims {
            triangles = triangles.saturating_add(p.triangles.len());
            vertices = vertices.saturating_add(p.positions.len());
            if triangles > MAX_DRAWN_TRIANGLES || vertices > MAX_DRAWN_VERTICES {
                return false;
            }
        }
    }
    true
}

/// `asset` posed at `time` of animation `anim` (the rest pose for `None`), placed in the scene
/// by `placement`.
pub(crate) fn pose<'a>(
    asset: &'a Asset,
    anim: Option<(usize, f64)>,
    placement: &M4,
) -> Vec<Posed<'a>> {
    let anim = anim.and_then(|(i, t)| asset.animations.get(i).map(|a| (a, t)));
    let (global, weights) = globals(asset, anim);
    let mut out = Vec::new();
    for node in mesh_nodes(asset) {
        let nd = &asset.nodes[node];
        let Some(prims) = nd.mesh.and_then(|m| asset.meshes.get(m)) else {
            continue;
        };
        let skin = nd.skin.and_then(|s| asset.skins.get(s));
        // A skinned mesh ignores its node's transform: its joints place it.
        let joint_mats: Option<Vec<M4>> = skin.map(|s| {
            s.joints
                .iter()
                .zip(&s.inverse_binds)
                .map(|(&j, ib)| global.get(j).copied().unwrap_or(M4::IDENTITY).then(*ib))
                .collect()
        });
        let node_m = placement.then(global[node]);
        for prim in prims {
            let w = &weights[node];
            let mut vertices = Vec::with_capacity(prim.positions.len());
            for (i, p) in prim.positions.iter().enumerate() {
                let mut pos = *p;
                let mut normal = prim.normals.as_ref().map(|n| n[i]);
                for (t, target) in prim.targets.iter().enumerate() {
                    let k = w.get(t).copied().unwrap_or(0.0);
                    if k == 0.0 {
                        continue;
                    }
                    if let Some(d) = target.positions.get(i) {
                        pos = pos + *d * k;
                    }
                    if let (Some(n), Some(d)) = (normal.as_mut(), target.normals.get(i)) {
                        *n = *n + *d * k;
                    }
                }
                let m = match (&joint_mats, &prim.joints, &prim.weights) {
                    (Some(mats), Some(joints), Some(wts)) => {
                        let mut skin_m = M4::ZERO;
                        let mut total = 0.0;
                        for (j, wt) in joints[i].iter().zip(wts[i]) {
                            if wt == 0.0 {
                                continue;
                            }
                            if let Some(jm) = mats.get(usize::from(*j)) {
                                skin_m.add_scaled(jm, wt);
                                total += wt;
                            }
                        }
                        if total > 0.0 {
                            placement.then(skin_m)
                        } else {
                            node_m
                        }
                    }
                    _ => node_m,
                };
                let normal = normal
                    .and_then(|n| m.normal_matrix().map(|nm| turn_normal(&nm, n)))
                    .and_then(V3::normalized);
                vertices.push(Vertex {
                    pos: m.point(pos),
                    normal,
                });
            }
            out.push(Posed {
                primitive: prim,
                vertices,
                mirrored: node_m.mirrors(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

    use super::super::asset::{Channel, Node};
    use super::*;

    fn spinning() -> Asset {
        let prim = Primitive {
            positions: vec![V3::new(1.0, 0.0, 0.0)],
            ..Primitive::default()
        };
        Asset {
            nodes: vec![Node {
                local: Local::Trs {
                    t: V3::ZERO,
                    r: Quat::IDENTITY,
                    s: V3::new(1.0, 1.0, 1.0),
                },
                mesh: Some(0),
                skin: None,
                children: vec![],
                weights: vec![],
            }],
            roots: vec![0],
            meshes: vec![vec![prim]],
            animations: vec![Animation {
                channels: vec![Channel {
                    node: 0,
                    path: Path::Rotation,
                    interpolation: Interpolation::Linear,
                    times: vec![0.0, 1.0],
                    values: {
                        let q = Quat::about(V3::new(0.0, 1.0, 0.0), FRAC_PI_2);
                        vec![0.0, 0.0, 0.0, 1.0, q.x, q.y, q.z, q.w]
                    },
                    width: 4,
                }],
                duration: 1.0,
            }],
            ..Asset::default()
        }
    }

    #[test]
    fn the_rest_pose_ignores_the_animation() {
        let asset = spinning();
        let posed = pose(&asset, None, &M4::IDENTITY);
        assert!((posed[0].vertices[0].pos - V3::new(1.0, 0.0, 0.0)).length() < 1e-12);
    }

    #[test]
    fn a_rotation_channel_turns_its_node_by_slerp() {
        let asset = spinning();
        let posed = pose(&asset, Some((0, 1.0)), &M4::IDENTITY);
        assert!((posed[0].vertices[0].pos - V3::new(0.0, 0.0, -1.0)).length() < 1e-9);
        let half = pose(&asset, Some((0, 0.5)), &M4::IDENTITY);
        let s = FRAC_1_SQRT_2;
        assert!((half[0].vertices[0].pos - V3::new(s, 0.0, -s)).length() < 1e-9);
    }
}
