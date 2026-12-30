//! The flat faces a 3D chart is built of, each lit by the way it faces, drawn back to front.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Item, PathBuilder};

use super::space::{P3, Space};
use crate::chart::context::Chart;
use crate::chart::paint::plain_line;
use crate::error::RenderError;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, OutlineSpec};

/// Which way a face of a box faces, which decides how it is lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Facing {
    Front,
    Back,
    Top,
    Bottom,
    Left,
    Right,
}

impl Facing {
    /// The way out of the face, a unit vector of the box (`z` into the depth).
    pub(super) fn normal(self) -> P3 {
        match self {
            Self::Front => [0.0, 0.0, -1.0],
            Self::Back => [0.0, 0.0, 1.0],
            Self::Top => [0.0, 1.0, 0.0],
            Self::Bottom => [0.0, -1.0, 0.0],
            Self::Left => [-1.0, 0.0, 0.0],
            Self::Right => [1.0, 0.0, 0.0],
        }
    }
}

/// The outward normal of the face with `corners`, wound as [`quad`] winds them: Newell's
/// sum over its edges, which holds for a face of any number of corners, concave too.
pub(super) fn normal_of(corners: &[P3]) -> P3 {
    let mut n = [0.0; 3];
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// The most pieces one 3D chart draws: faces, and the copies of a picture laid on them. Every
/// loop that builds pieces takes them from one [`Budget`], so no product of capped counts
/// (series by categories, cells by bands, faces by copies) passes it.
pub(super) const MAX_PIECES: usize = 200_000;

/// What a 3D chart past [`MAX_PIECES`] approximates: the pieces past the budget are left out.
pub(crate) const PIECES_CUT: &str =
    "a 3D chart of more faces than the renderer draws, drawn in part";

/// The pieces a 3D chart may still draw, and whether it was refused any.
#[derive(Debug)]
pub(super) struct Budget {
    left: usize,
    refused: bool,
}

impl Budget {
    /// A chart's whole budget.
    pub(super) fn new() -> Self {
        Self::of(MAX_PIECES)
    }

    /// A budget of `pieces`.
    pub(super) fn of(pieces: usize) -> Self {
        Self {
            left: pieces,
            refused: false,
        }
    }

    /// The pieces left.
    pub(super) fn left(&self) -> usize {
        self.left
    }

    /// Whether `n` more pieces fit, taking them when they do.
    pub(super) fn take(&mut self, n: usize) -> bool {
        if n <= self.left {
            self.left -= n;
            true
        } else {
            self.refused = true;
            false
        }
    }

    /// Reports the chart drawn in part when it was refused pieces.
    pub(super) fn report(&self, chart: &Chart<'_, '_>) {
        if self.refused {
            chart.env.note(PIECES_CUT);
        }
    }
}

/// The width of the edge a face without a line is drawn with, px.
const SEAM_PX: f64 = 0.5;

/// One flat face: its corners in the box, how it is painted, and the key it is drawn in
/// order by.
#[derive(Debug, Clone)]
pub(super) struct Face {
    pub corners: Vec<P3>,
    pub fill: Option<FillSpec>,
    pub line: Option<OutlineSpec>,
    /// Faces are drawn by this key, the largest first: how far the solid they belong to
    /// stands from the viewer, then the order solids side by side are drawn in.
    pub order: (f64, f64, f64),
    /// What the face draws in place of its fill, where it draws more than a colour (a picture
    /// laid on it); its line is drawn over it.
    pub art: Vec<Item>,
}

/// The faces `faces` drawn back to front.
pub(super) fn draw(
    chart: &Chart<'_, '_>,
    space: &Space,
    mut faces: Vec<Face>,
) -> Result<Vec<Item>, RenderError> {
    faces.sort_by(|a, b| {
        b.order
            .0
            .total_cmp(&a.order.0)
            .then(b.order.1.total_cmp(&a.order.1))
            .then(b.order.2.total_cmp(&a.order.2))
    });
    let mut out = Vec::new();
    for mut face in faces {
        // A face drawing art draws only its own line over it.
        let art = !face.art.is_empty();
        if art {
            out.append(&mut face.art);
            if face.line.is_none() {
                continue;
            }
            face.fill = None;
        }
        let mut path = PathBuilder::new();
        for (i, corner) in face.corners.iter().enumerate() {
            let p = space.page(*corner);
            if i == 0 {
                path.move_to(p.x, p.y);
            } else {
                path.line_to(p.x, p.y);
            }
        }
        if face.corners.len() > 2 {
            path.close();
        }
        // A face without a line is edged in its own fill, so two faces meeting at an edge
        // leave no seam of the background between them: PowerPoint's picture of a box shows
        // none.
        let seam = match (&face.fill, &face.line) {
            (Some(FillSpec::Solid(color)), None) => Some(plain_line(*color, SEAM_PX)),
            (Some(FillSpec::Gradient(run)), None) => Some(OutlineSpec {
                fill: LineFill::Gradient(run.clone()),
                ..plain_line(ResolvedColor::opaque(Rgb::new(0, 0, 0)), SEAM_PX)
            }),
            _ => None,
        };
        let line = face.line.map(|line| OutlineSpec {
            width: space.line_width(line.width, &face.corners),
            ..line
        });
        let edged = line.is_some();
        let line = line.or(seam);
        let fill = face.fill.as_ref();
        let env = &chart.env;
        let mut drawn = env.path_item_as_stated(path.finish()?, fill, line.as_ref())?;
        // The gradient of a seam is the face's own run.
        if !edged
            && let Some(Item::Path(face)) = &mut drawn
            && let (Some(fill), Some(seam)) = (&face.fill, &mut face.stroke)
        {
            seam.paint = fill.paint.clone();
        }
        out.extend(drawn);
    }
    Ok(out)
}

/// Whether the face with `corners` faces the viewer on the page. The corners run so that
/// `(b - a) x (c - a)` points out of the solid ([`quad`]).
pub(super) fn faces_viewer(space: &Space, corners: &[P3]) -> bool {
    let pts: Vec<_> = corners.iter().map(|c| space.page(*c)).collect();
    let area: f64 = pts
        .iter()
        .zip(pts.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    // The page's y runs down: a face turned to the viewer winds this way round.
    area > 0.0
}

/// The four corners of the face from `a` along `u`, then `v`, whose outward side is `u x v`.
pub(super) fn quad(a: P3, u: P3, v: P3) -> Vec<P3> {
    let add = |p: P3, q: P3| [p[0] + q[0], p[1] + q[1], p[2] + q[2]];
    vec![a, add(a, u), add(add(a, u), v), add(a, v)]
}

/// The faces of the box from `lo` to `hi`, each with the way it faces.
pub(super) fn box_faces(lo: P3, hi: P3) -> [(Facing, Vec<P3>); 6] {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let (dx, dy, dz) = (
        [x1 - x0, 0.0, 0.0],
        [0.0, y1 - y0, 0.0],
        [0.0, 0.0, z1 - z0],
    );
    [
        (Facing::Front, quad([x0, y0, z0], dy, dx)),
        (Facing::Back, quad([x0, y0, z1], dx, dy)),
        (Facing::Right, quad([x1, y0, z0], dy, dz)),
        (Facing::Left, quad([x0, y0, z0], dz, dy)),
        (Facing::Top, quad([x0, y1, z0], dz, dx)),
        (Facing::Bottom, quad([x0, y0, z0], dx, dz)),
    ]
}
