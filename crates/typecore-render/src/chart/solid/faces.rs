//! The flat faces a 3D chart is built of, each lit by the way it faces, drawn back to front.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{Item, PathBuilder};

use super::space::{P3, Space};
use crate::chart::context::Chart;
use crate::chart::paint::plain_line;
use crate::error::RenderError;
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

    /// `color` as a face facing this way draws it ([`lit`]).
    pub(super) fn lit(self, color: ResolvedColor) -> ResolvedColor {
        lit(self.normal(), color)
    }
}

/// The share of its colour every face keeps, however it faces, and the share the light adds
/// to a face turned toward it, times the cosine between them; and the light's direction, a
/// unit vector of the box toward the light (`z` into the depth).
///
/// PowerPoint 16.114 lights a 3D chart with an ambient light of 0.4 and one directional light
/// of 0.75 whose direction is (0.4, 0.6, 1) toward the viewer, up and to the right. Its 300 dpi
/// pictures
/// of the `view` and `bars` documents (`testing/powerpoint-probes/chart-3d`) agree within 2 levels:
/// of E04040 the front drew E14040, the top AB3030, the right side 8F2828, the left side and
/// the bottom 581818, and a cylinder's brightest line stood 22 degrees right of its front.
/// PowerPoint turns the light by the view's matrix, flipping it past `c:rotY` 90, 180 and 270;
/// the front drew brighter under views showing its left side or its bottom (`view` slides 2, 5
/// and 6, up to EB4A4A), which this light, held to the box, does not follow.
const AMBIENT: f64 = 0.4;
const DIFFUSE: f64 = 0.75;
/// (0.4, 0.6, 1) normalised, `z` into the depth.
const LIGHT: P3 = [
    0.324_442_842_261_334,
    0.486_664_263_392_001,
    -0.811_107_105_653_335,
];

/// How a chart's faces are lit: the share every face keeps, the share the light adds times
/// the cosine between a face and the light, and the light's direction in the box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Light {
    pub ambient: f64,
    pub diffuse: f64,
    pub toward: P3,
}

/// The light of the column, bar, line, area and pie charts ([`AMBIENT`]).
pub(super) const BOX_LIGHT: Light = Light {
    ambient: AMBIENT,
    diffuse: DIFFUSE,
    toward: LIGHT,
};

/// A surface's light. PowerPoint lights a chart in one of three modes: the box light turned
/// with the view ([`BOX_LIGHT`]), or one of two lights fixed to the view, (-1, 1, -1)
/// and (1, 1, -1), all with ambient 0.4 and diffuse 0.75. The surface takes the second fixed
/// light, from the right, from above and from the viewer alike as the view sees them: of the
/// 18 facets of `kinds` slide 11 (a top view) the light fixed to the view matched each facet
/// within 0.012 of its share of its band's colour and the box light did not.
///
/// The shares came out 0.88 of 0.4 and 0.75 (a free fit gave 0.354 and 0.653): PowerPoint's
/// surface material takes that much of each band's colour. The factor is the measurement.
pub(super) const SURFACE_MATERIAL: f64 = 0.88;
pub(super) const SURFACE_AMBIENT: f64 = AMBIENT * SURFACE_MATERIAL;
pub(super) const SURFACE_DIFFUSE: f64 = DIFFUSE * SURFACE_MATERIAL;
/// The second fixed light, (1, 1, -1) toward the light with `z` into the screen, as this
/// module's view runs it: right, up and toward the viewer, normalized.
pub(super) const SURFACE_VIEW_LIGHT: P3 = [
    0.577_350_269_189_626,
    0.577_350_269_189_626,
    0.577_350_269_189_626,
];

/// `color` on a face whose outward normal is `normal` under the box light ([`AMBIENT`]).
pub(super) fn lit(normal: P3, color: ResolvedColor) -> ResolvedColor {
    lit_by(&BOX_LIGHT, normal, color)
}

/// `color` on a face whose outward normal is `normal` under `light`.
pub(super) fn lit_by(light: &Light, normal: P3, color: ResolvedColor) -> ResolvedColor {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let l = light.toward;
    let toward = if length > 0.0 {
        (normal[0] * l[0] + normal[1] * l[1] + normal[2] * l[2]) / length
    } else {
        0.0
    };
    let share = light.ambient + light.diffuse * toward.max(0.0);
    // A share of a byte stays a byte.
    let channel = |v: u8| (f64::from(v) * share).round().clamp(0.0, 255.0) as u8;
    ResolvedColor {
        rgb: Rgb::new(
            channel(color.rgb.r),
            channel(color.rgb.g),
            channel(color.rgb.b),
        ),
        alpha: color.alpha,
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

/// The width of the edge a face of one colour is drawn with, px.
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
        // A face of one colour is edged in its own colour, so two faces meeting at an edge
        // leave no seam of the background between them: PowerPoint's picture of a box shows
        // none.
        let seam = match (&face.fill, &face.line) {
            (Some(FillSpec::Solid(color)), None) => Some(plain_line(*color, SEAM_PX)),
            _ => None,
        };
        let line = face.line.as_ref().or(seam.as_ref());
        out.extend(
            chart
                .env
                .path_item(path.finish()?, face.fill.as_ref(), line)?,
        );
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
