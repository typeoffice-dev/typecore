//! Where the label of a 3D pie's slice stands: flat on the page, against the disc as it lands there.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-3d`, `pie-labels`: pies tilted by 10,
//! 30 and 75 degrees, turned, exploded and seen without perspective, their labels of one and two
//! lines at 10 and 18 pt.

use typecore_model::chart::LabelPosition;

use super::{BOX_ROOM, Fit, LINES_DROP, LabelGeom, Outside, Placed, Rim, SliceLeader, centred};

/// A slice of a 3D pie where its label looks for it, px of the page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Disc {
    /// The middle of a label at `ctr`.
    pub ring: (f64, f64),
    /// The point the box of a label at `inEnd` reaches out to.
    pub inside: (f64, f64),
    /// The point the box of a label at `outEnd` reaches in to.
    pub outside: (f64, f64),
    /// The rim at the slice's middle, on the face the label stands by: a leader line starts there.
    pub rim: (f64, f64),
    /// The rims of the disc's two faces.
    pub rims: [Rim; 2],
    /// From the disc's middle to its rim at the slice's middle.
    pub way: (f64, f64),
    /// The slice's part of the face, where a label at `bestFit` finds its place; none where that face
    /// is seen edge on.
    pub fit: Option<Fit>,
}

impl Disc {
    /// The leader line of the slice's label: from the rim to the edge of the label's box, level 6 px
    /// over its middle (slide 22, a label of one line).
    pub(super) fn leader(&self) -> SliceLeader {
        SliceLeader {
            from: self.rim,
            gap: BOX_ROOM.0,
            drop: -6.0 - LINES_DROP,
        }
    }

    /// What the label stands against that finds no place for its box, `half` its width and its height,
    /// inside the slice; none where it finds one.
    pub(super) fn outside(&self, half: (f64, f64)) -> Option<Outside> {
        if self.fit.is_some_and(|fit| fit.place(half).is_some()) {
            return None;
        }
        let long = libm::hypot(self.way.0, self.way.1).max(1e-9);
        Some(Outside {
            rims: self.rims,
            from: self.rim,
            way: (self.way.0 / long, self.way.1 / long),
        })
    }

    /// Where the label of `g` stands at `pos`; at `bestFit` inside the slice where its box finds room
    /// there, else outside by itself ([`Outside::alone`]).
    ///
    /// Its box touches the point it stands by with the part of its edge that lies the way the slice
    /// does: across the page the whole half of its width where the way is flatter than it is steep,
    /// and as much of half its height as the way rises (labels at one point, 7.2 pt wider and 12.2 pt
    /// higher, moved by half of the one and by 0.594, 0.561, 0.485 and 0.326 of half of the other on
    /// four slices whose ways rise by 0.597, 0.558, 0.482 and 0.329).
    pub(super) fn place(&self, pos: LabelPosition, g: &LabelGeom) -> Placed {
        let half = g.half_box();
        let steepest = self.way.0.abs().max(self.way.1.abs()).max(1e-9);
        let reach = (
            half.0 * self.way.0 / steepest,
            half.1 * self.way.1 / steepest,
        );
        let outside = (self.outside.0 + reach.0, self.outside.1 + reach.1);
        let (x, y) = match pos {
            LabelPosition::OutEnd => outside,
            LabelPosition::InEnd => (self.inside.0 - reach.0, self.inside.1 - reach.1),
            LabelPosition::BestFit => match self.fit.and_then(|fit| fit.place(half)) {
                Some(inside) => inside,
                None => self
                    .outside(half)
                    .map_or(outside, |stands| stands.alone(half)),
            },
            _ => self.ring,
        };
        centred(x, y + LINES_DROP, g)
    }
}
