//! A model posed at a moment of one of its animations (or at rest), its vertices carried into
//! the scene: morph targets weighed in, skins bent, node transforms and the model's placement
//! applied.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::mem;

use super::asset::{Animation, Asset, Channel, Interpolation, Local, Path, Primitive, Skin};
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

/// The first `taken` of the numbers channel `c` gives at `time` (all of them where it gives
/// fewer).
fn sample(c: &Channel, time: f64, taken: usize) -> Vec<f64> {
    let w = c.width;
    let taken = taken.min(w);
    let keys = c.times.len();
    let value = |k: usize| -> &[f64] {
        match c.interpolation {
            Interpolation::Cubic => &c.values[(k * 3 + 1) * w..][..taken],
            _ => &c.values[k * w..][..taken],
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
            let m0 = &c.values[(k * 3 + 2) * w..][..taken];
            let m1 = &c.values[(k + 1) * 3 * w..][..taken];
            let (u2, u3) = (u * u, u * u * u);
            let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
            let h10 = u3 - 2.0 * u2 + u;
            let h01 = -2.0 * u3 + 3.0 * u2;
            let h11 = u3 - u2;
            (0..taken)
                .map(|i| h00 * p0[i] + h10 * dt * m0[i] + h01 * p1[i] + h11 * dt * m1[i])
                .collect()
        }
    }
}

/// Every node's transform to the model's root at `time` of `anim` (`None` for the rest pose).
fn globals(asset: &Asset, anim: Option<(&Animation, f64)>) -> Vec<M4> {
    let n = asset.nodes.len();
    let mut animated = vec![Animated::default(); n];
    if let Some((anim, time)) = anim {
        for c in &anim.channels {
            if c.node >= n || c.path == Path::Weights {
                continue;
            }
            let v = sample(c, time, c.width);
            let part = &mut animated[c.node];
            match c.path {
                Path::Translation => part.t = Some(V3::new(v[0], v[1], v[2])),
                Path::Scale => part.s = Some(V3::new(v[0], v[1], v[2])),
                Path::Rotation => {
                    part.r = Some(
                        Quat {
                            x: v[0],
                            y: v[1],
                            z: v[2],
                            w: v[3],
                        }
                        .normalized(),
                    );
                }
                Path::Weights => {}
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
    for (i, parent) in scene_nodes(asset) {
        let parent = parent.map_or(M4::IDENTITY, |p| global[p]);
        global[i] = parent.then(local(i));
    }
    global
}

/// The nodes of the drawn scene, each once with the one it stands in, in the scene's order. What
/// the walk keeps goes by the nodes, however often they are named as children.
fn scene_nodes(asset: &Asset) -> Vec<(usize, Option<usize>)> {
    let mut seen = vec![false; asset.nodes.len()];
    let mut out = Vec::new();
    let mut enter = |node: usize, parent: Option<usize>| {
        let new = seen
            .get_mut(node)
            .is_some_and(|seen| !mem::replace(seen, true));
        if new {
            out.push((node, parent));
        }
        new
    };
    // The nodes being gone through, each with how many of its children were.
    let mut open: Vec<(usize, usize)> = Vec::new();
    for &root in &asset.roots {
        if enter(root, None) {
            open.push((root, 0));
        }
        while let Some((node, next)) = open.last_mut() {
            let node = *node;
            let Some(&child) = asset.nodes[node].children.get(*next) else {
                open.pop();
                continue;
            };
            *next += 1;
            if enter(child, Some(node)) {
                open.push((child, 0));
            }
        }
    }
    out
}

/// The nodes of the drawn scene that carry a mesh, each once, in the scene's order.
fn mesh_nodes(asset: &Asset) -> impl Iterator<Item = usize> {
    scene_nodes(asset)
        .into_iter()
        .map(|(node, _)| node)
        .filter(|node| asset.nodes[*node].mesh.is_some())
}

/// The most triangles a model draws, every instance of a mesh counted: past it the model is
/// refused, so a small file whose nodes repeat one mesh cannot ask for unbounded work.
pub(crate) const MAX_DRAWN_TRIANGLES: usize = 4_000_000;

/// The most vertices a model poses, every instance counted.
pub(crate) const MAX_DRAWN_VERTICES: usize = 8_000_000;

/// The most offsets of morph targets a model weighs, one for each vertex and target, every
/// instance counted.
pub(crate) const MAX_MORPH_OFFSETS: usize = 64_000_000;

/// The most joints the skins of a model place, each skin worn counted once. A vertex names its
/// joints in sixteen bits, so one skin has no use for more than 65,536.
pub(crate) const MAX_DRAWN_JOINTS: usize = 1 << 20;

/// What the mesh instances of a drawn scene pose together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Posing {
    pub triangles: usize,
    pub vertices: usize,
    pub morph_offsets: usize,
    pub joints: usize,
}

/// What the drawn scene of `asset` poses; `None` past [`MAX_DRAWN_TRIANGLES`],
/// [`MAX_DRAWN_VERTICES`], [`MAX_MORPH_OFFSETS`] or [`MAX_DRAWN_JOINTS`].
pub(crate) fn posing(asset: &Asset) -> Option<Posing> {
    let mut all = Posing::default();
    let mut worn = HashSet::new();
    for node in mesh_nodes(asset) {
        if let Some(index) = asset.nodes[node].skin
            && let Some(skin) = asset.skins.get(index)
            && worn.insert(index)
        {
            all.joints = all.joints.saturating_add(skin.joints.len());
            if all.joints > MAX_DRAWN_JOINTS {
                return None;
            }
        }
        let Some(prims) = asset.nodes[node].mesh.and_then(|m| asset.meshes.get(m)) else {
            continue;
        };
        for p in prims {
            let vertices = p.positions.len();
            let offsets = vertices.saturating_mul(p.targets.len());
            all.triangles = all.triangles.saturating_add(p.triangles.len());
            all.vertices = all.vertices.saturating_add(vertices);
            all.morph_offsets = all.morph_offsets.saturating_add(offsets);
            if all.triangles > MAX_DRAWN_TRIANGLES
                || all.vertices > MAX_DRAWN_VERTICES
                || all.morph_offsets > MAX_MORPH_OFFSETS
            {
                return None;
            }
        }
    }
    Some(all)
}

/// Where each joint of `skin` carries what it moves.
fn joint_matrices(skin: &Skin, global: &[M4]) -> Vec<M4> {
    let undone = skin.inverse_binds.as_deref().unwrap_or_default();
    skin.joints
        .iter()
        .enumerate()
        .map(|(n, &j)| {
            let placed = global.get(j).copied().unwrap_or(M4::IDENTITY);
            placed.then(undone.get(n).copied().unwrap_or(M4::IDENTITY))
        })
        .collect()
}

/// `asset` posed at `time` of animation `anim` (the rest pose for `None`), placed in the scene
/// by `placement`.
pub(crate) fn pose<'a>(
    asset: &'a Asset,
    anim: Option<(usize, f64)>,
    placement: &M4,
) -> Vec<Posed<'a>> {
    let anim = anim.and_then(|(i, t)| asset.animations.get(i).map(|a| (a, t)));
    let global = globals(asset, anim);
    // The channels that weigh the morph targets of a node, by the node.
    let weighed: HashMap<usize, (&Channel, f64)> = anim
        .iter()
        .flat_map(|(anim, time)| anim.channels.iter().map(|c| (c, *time)))
        .filter(|(c, _)| c.path == Path::Weights)
        .map(|(c, time)| (c.node, (c, time)))
        .collect();
    // A skin's matrices do not depend on the node that wears it.
    let mut skins: HashMap<usize, Vec<M4>> = HashMap::new();
    let mut out = Vec::new();
    for node in mesh_nodes(asset) {
        let nd = &asset.nodes[node];
        let Some(prims) = nd.mesh.and_then(|m| asset.meshes.get(m)) else {
            continue;
        };
        // A skinned mesh ignores its node's transform: its joints place it.
        let joint_mats: Option<&[M4]> = nd.skin.and_then(|index| {
            let skin = asset.skins.get(index)?;
            let kept = skins.entry(index);
            Some(&**kept.or_insert_with(|| joint_matrices(skin, &global)))
        });
        let node_m = placement.then(global[node]);
        let targets = prims.iter().map(|p| p.targets.len()).max().unwrap_or(0);
        let w: Cow<'_, [f64]> = match weighed.get(&node) {
            Some((c, time)) => Cow::Owned(sample(c, *time, targets)),
            None => Cow::Borrowed(&nd.weights),
        };
        for prim in prims {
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
                let m = match (joint_mats, &prim.joints, &prim.weights) {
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
    use std::sync::Arc;

    use super::super::asset::Node;
    use super::*;

    fn spinning() -> Asset {
        let prim = Primitive {
            positions: vec![V3::new(1.0, 0.0, 0.0)].into(),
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
                weights: Arc::default(),
            }],
            roots: vec![0],
            meshes: vec![vec![prim]],
            animations: vec![Animation {
                channels: vec![Channel {
                    node: 0,
                    path: Path::Rotation,
                    interpolation: Interpolation::Linear,
                    times: vec![0.0, 1.0].into(),
                    values: {
                        let q = Quat::about(V3::new(0.0, 1.0, 0.0), FRAC_PI_2);
                        vec![0.0, 0.0, 0.0, 1.0, q.x, q.y, q.z, q.w].into()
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
