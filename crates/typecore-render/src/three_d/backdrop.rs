//! The plane behind an element that takes its shadows and its reflection
//! (`a:scene3d/a:backdrop`).

use typecore_draw::{
    Affine, Corner, DrawError, Group, Item, Plane, PlaneOutline, PlanePaint, Point, Rect, Sight,
    Solid, Warp,
};

use super::camera::Projection;
use super::light::{self, Vec3};
use super::spec::ThreeD;

/// The plane behind an element, as the camera of its scene sees it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Backdrop {
    projection: Projection,
    /// The middle of the element's box.
    centre: (f64, f64),
    /// The point of the plane that takes the top left corner of the element's flat box, from the
    /// middle of the element.
    origin: Vec3,
    across: Vec3,
    down: Vec3,
}

impl ThreeD {
    /// The backdrop of the element `w` by `h`; `None` when the plane faces away from the camera,
    /// which shows nothing on it. The plane passes through the element's top-left corner moved by
    /// the stated anchor, at the anchor's depth, or without a stated backdrop at the back of the
    /// element's depth facing the viewer; the downward axis of what lies on it runs along `up` and
    /// its across axis along `up × norm`.
    ///
    /// Measured in PowerPoint 16.114 (`three-d-placement`, `shadow`): an
    /// anchor of one inch across or down moved the shadow 96 px, an `up`
    /// along `x`, `-x` or `-y` turned it about the shape's top-left corner
    /// by a quarter turn either way or a half turn, a plane tilted 45
    /// degrees drew it 0.707 times as tall under `orthographicFront`, one
    /// facing away drew none, and under `perspectiveFront` a shape 1 inch
    /// deep drew its shadow as small as a backdrop anchored 1 inch behind.
    pub(crate) fn backdrop(&self, w: f64, h: f64) -> Option<Backdrop> {
        let (anchor, norm, up) = match self.scene.backdrop {
            Some(b) => (b.anchor, b.norm, b.up),
            None => ([0.0, 0.0, -self.depth()], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        };
        let n = unit(norm)?;
        let along = light::dot(up, n);
        let down = unit([
            up[0] - along * n[0],
            up[1] - along * n[1],
            up[2] - along * n[2],
        ])?;
        let projection = Projection::of(&self.scene, self.placing, w, h);
        let origin = [anchor[0] - w / 2.0, anchor[1] - h / 2.0, anchor[2]];
        projection.faces_viewer_at(n, origin).then(|| Backdrop {
            projection,
            centre: (w / 2.0, h / 2.0),
            origin,
            across: cross(down, n),
            down,
        })
    }
}

impl Backdrop {
    /// The point of the plane under `(x, y)` of the element's flat box, as the camera shows it.
    fn corner(&self, x: f64, y: f64) -> Corner {
        let point = [0, 1, 2].map(|k| self.origin[k] + x * self.across[k] + y * self.down[k]);
        Corner {
            source: Point::new(x, y),
            ..self.projection.corner(point, self.centre)
        }
    }

    /// `item`, which draws within `area` of the element's flat box, on the plane; `None` where the
    /// camera sees the plane from its edge.
    pub(crate) fn lay(&self, item: Item, area: Rect) -> Result<Option<Item>, DrawError> {
        let corners = area.corners().map(|p| self.corner(p.x, p.y));
        let [top_left, top_right, _, bottom_left] = corners;
        let nearest = corners.iter().map(|c| c.distance).fold(f64::MAX, f64::min);
        let farthest = corners.iter().map(|c| c.distance).fold(f64::MIN, f64::max);
        // Every point of a plane as far from the eye as any other moves alike.
        if farthest - nearest <= farthest.abs() * 1e-9 {
            let map =
                |to: Point, from: Point, by: f64| ((to.x - from.x) / by, (to.y - from.y) / by);
            let (a, b) = map(top_right.page, top_left.page, area.width);
            let (c, d) = map(bottom_left.page, top_left.page, area.height);
            let mut laid = Group::new(vec![item]);
            laid.transform = Affine::new([
                a,
                b,
                c,
                d,
                top_left.page.x - a * area.x - c * area.y,
                top_left.page.y - b * area.x - d * area.y,
            ]);
            return Ok(Some(Item::Group(laid)));
        }
        let Some(sight) = Sight::through([top_left, top_right, bottom_left]) else {
            return Ok(None);
        };
        let plane = Plane {
            outline: PlaneOutline::Quad(corners.map(|corner| corner.page)),
            sight,
            paint: PlanePaint::Drawing,
            shading: None,
            beneath: false,
        };
        let solid = Solid::new(vec![plane], Vec::new())?;
        Warp::over(Group::new(vec![item]), area, solid)
            .map(Item::Warp)
            .map(Some)
    }
}

fn unit(v: Vec3) -> Option<Vec3> {
    let len = light::dot(v, v).sqrt();
    (len > f64::EPSILON).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
