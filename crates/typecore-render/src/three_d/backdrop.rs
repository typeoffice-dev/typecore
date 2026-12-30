//! The plane behind a shape that takes its shadow (`a:scene3d/a:backdrop`).

use typecore_draw::Affine;

use super::camera::Projection;
use super::light;
use super::spec::ThreeD;

impl ThreeD {
    /// Where a shadow of the shape `w` by `h` is drawn: the map laying the
    /// flat shadow, in the shape's box, on the backdrop plane as the camera
    /// sees it, or `None` when the plane faces away from the camera, which
    /// draws no shadow. The plane passes through the shape's top-left
    /// corner moved by the backdrop's anchor, at the anchor's depth, or
    /// without a backdrop at the back of the shape's depth facing the
    /// viewer; the shadow's downward axis lies along `up` and its across
    /// axis along `up × norm`.
    ///
    /// Measured in PowerPoint 16.114 (`three-d-placement`, `shadow`): an
    /// anchor of one inch across or down moved the shadow 96 px, an `up`
    /// along `x`, `-x` or `-y` turned it about the shape's top-left corner
    /// by a quarter turn either way or a half turn, a plane tilted 45
    /// degrees drew it 0.707 times as tall under `orthographicFront`, one
    /// facing away drew none, and under `perspectiveFront` a shape 1 inch
    /// deep drew its shadow as small as a backdrop anchored 1 inch behind.
    pub(crate) fn shadow_plane(&self, w: f64, h: f64) -> Option<Affine> {
        let backdrop = self.scene.backdrop;
        let (anchor, norm, up) = match backdrop {
            Some(b) => (b.anchor, b.norm, b.up),
            None => ([0.0, 0.0, -self.depth()], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        };
        let n = unit(norm)?;
        let along = light::dot(up, n);
        let y = unit([
            up[0] - along * n[0],
            up[1] - along * n[1],
            up[2] - along * n[2],
        ])?;
        let x = cross(y, n);
        let projection = Projection::of(&self.scene, self.placing, w, h);
        let origin = [anchor[0] - w / 2.0, anchor[1] - h / 2.0, anchor[2]];
        if !projection.faces_viewer_at(n, origin) {
            return None;
        }
        let at = |u: f64, v: f64| {
            let p = [
                origin[0] + u * x[0] + v * y[0],
                origin[1] + u * x[1] + v * y[1],
                origin[2] + u * x[2] + v * y[2],
            ];
            let (px, py) = projection.project(p);
            (px + w / 2.0, py + h / 2.0)
        };
        Some(Affine::new(fit_corners(at, w, h)))
    }
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = light::dot(v, v).sqrt();
    (len > f64::EPSILON).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The affine map (`a b c d e f`) nearest, by least squares over the four
/// corners of a box `w` by `h`, to `at`: exact where `at` is affine.
// The matrix entries keep the names SVG gives them.
#[allow(clippy::many_single_char_names)]
fn fit_corners(at: impl Fn(f64, f64) -> (f64, f64), w: f64, h: f64) -> [f64; 6] {
    let (cx, cy) = (w / 2.0, h / 2.0);
    let corners = [(-cx, -cy), (cx, -cy), (cx, cy), (-cx, cy)];
    let mapped = corners.map(|(u, v)| at(u + cx, v + cy));
    let mean = |k: fn((f64, f64)) -> f64| mapped.iter().map(|&p| k(p)).sum::<f64>() / 4.0;
    let (mx, my) = (mean(|p| p.0), mean(|p| p.1));
    let along = |k: fn((f64, f64)) -> f64, axis: usize, span: f64| {
        if span <= f64::EPSILON {
            0.0
        } else {
            corners
                .iter()
                .zip(mapped)
                .map(|(&c, p)| if axis == 0 { c.0 } else { c.1 } * k(p))
                .sum::<f64>()
                / (4.0 * span * span)
        }
    };
    let (a, c) = (along(|p| p.0, 0, cx), along(|p| p.0, 1, cy));
    let (b, d) = (along(|p| p.1, 0, cx), along(|p| p.1, 1, cy));
    [a, b, c, d, mx - a * cx - c * cy, my - b * cx - d * cy]
}
