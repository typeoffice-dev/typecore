//! Where a filter's result is needed: square tiles of a plane, each needed or
//! not.
//!
//! A primitive computes its result only on the tiles a later primitive reads,
//! so the work follows what can show. The last primitive's result is needed
//! everywhere; a merge needs nothing of a layer under a tile its source graphic
//! covers opaquely, since over leaves an opaque top as it is; a blur, whose
//! running sums carry their rounding along whole lines, needs its input
//! everywhere; a morphology needs it as far around as its window reaches, an
//! offset where its pixels come from, and a pixel-by-pixel primitive where its
//! own result is needed.

use slideglance_draw::{Filter, FilterSpace, Input, Primitive};
use vello_cpu::Pixmap;

use super::ops;

/// The side of a tile, in pixels.
pub(crate) const TILE: usize = 64;

/// The tiles of a `width` by `height` plane that are needed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Roi {
    width: usize,
    height: usize,
    cols: usize,
    rows: usize,
    bits: Vec<bool>,
}

impl Roi {
    /// No tile of the plane.
    pub(crate) fn none(width: usize, height: usize) -> Self {
        let (cols, rows) = (width.div_ceil(TILE), height.div_ceil(TILE));
        Self {
            width,
            height,
            cols,
            rows,
            bits: vec![false; cols * rows],
        }
    }

    /// Every tile of the plane.
    pub(crate) fn all(width: usize, height: usize) -> Self {
        let mut roi = Self::none(width, height);
        roi.bits.fill(true);
        roi
    }

    pub(crate) fn is_all(&self) -> bool {
        self.bits.iter().all(|b| *b)
    }

    pub(crate) fn is_none(&self) -> bool {
        !self.bits.iter().any(|b| *b)
    }

    /// How many tiles across and down.
    pub(crate) fn grid(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    /// True when tile `tx`, `ty` is needed.
    pub(crate) fn has(&self, tx: usize, ty: usize) -> bool {
        self.get(tx, ty)
    }

    #[cfg(test)]
    pub(crate) fn set(&mut self, tx: usize, ty: usize) {
        self.bits[ty * self.cols + tx] = true;
    }

    fn get(&self, tx: usize, ty: usize) -> bool {
        self.bits[ty * self.cols + tx]
    }

    /// The tiles of either.
    pub(crate) fn union(&mut self, other: &Self) {
        for (a, b) in self.bits.iter_mut().zip(&other.bits) {
            *a |= *b;
        }
    }

    /// The tiles of `self` that `mask` leaves out.
    pub(crate) fn without(&self, mask: &[bool]) -> Self {
        let mut out = self.clone();
        for (a, m) in out.bits.iter_mut().zip(mask) {
            *a &= !*m;
        }
        out
    }

    /// The tiles holding a pixel within `rx` columns and `ry` rows of one of these.
    pub(crate) fn grown(&self, rx: usize, ry: usize) -> Self {
        let (gx, gy) = (rx.div_ceil(TILE), ry.div_ceil(TILE));
        let mut out = Self::none(self.width, self.height);
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                if !self.get(tx, ty) {
                    continue;
                }
                for y in ty.saturating_sub(gy)..(ty + gy + 1).min(self.rows) {
                    for x in tx.saturating_sub(gx)..(tx + gx + 1).min(self.cols) {
                        out.bits[y * self.cols + x] = true;
                    }
                }
            }
        }
        out
    }

    /// The tiles a result moved by `dx`, `dy` pixels reads to fill these.
    pub(crate) fn moved_from(&self, dx: isize, dy: isize) -> Self {
        let mut out = Self::none(self.width, self.height);
        // Pixels a..b of a tile come from a - d..b - d, cut to the plane.
        let span = |t: usize, d: isize, side: usize| {
            let d = ops::held(d, side);
            let lo = ((t * TILE) as isize - d).max(0);
            let hi = (((t + 1) * TILE).min(side) as isize - d).min(side as isize);
            if lo >= hi {
                0..0
            } else {
                lo as usize / TILE..(hi as usize - 1) / TILE + 1
            }
        };
        for ty in 0..self.rows {
            for tx in 0..self.cols {
                if !self.get(tx, ty) {
                    continue;
                }
                for y in span(ty, dy, self.height) {
                    for x in span(tx, dx, self.width) {
                        out.bits[y * self.cols + x] = true;
                    }
                }
            }
        }
        out
    }

    /// The needed columns of each row of tiles, as pixel spans `x0..x1`, joined
    /// where tiles touch.
    pub(crate) fn spans(&self) -> Vec<Vec<(usize, usize)>> {
        (0..self.rows)
            .map(|ty| runs((0..self.cols).map(|tx| self.get(tx, ty)), self.width))
            .collect()
    }

    /// The needed rows of each column of tiles, as pixel runs `y0..y1`.
    pub(crate) fn runs(&self) -> Vec<Vec<(usize, usize)>> {
        (0..self.cols)
            .map(|tx| runs((0..self.rows).map(|ty| self.get(tx, ty)), self.height))
            .collect()
    }

    /// For each tile, whether `opaque(x, y)` holds for every pixel in it.
    pub(crate) fn tiles_where(
        width: usize,
        height: usize,
        opaque: impl Fn(usize, usize) -> bool,
    ) -> Vec<bool> {
        let roi = Self::none(width, height);
        let mut out = vec![true; roi.cols * roi.rows];
        for ty in 0..roi.rows {
            for tx in 0..roi.cols {
                let ok = (ty * TILE..((ty + 1) * TILE).min(height))
                    .all(|y| (tx * TILE..((tx + 1) * TILE).min(width)).all(|x| opaque(x, y)));
                out[ty * roi.cols + tx] = ok;
            }
        }
        out
    }
}

/// The tiles each result of a filter, its source graphic and its source alpha are
/// needed on.
pub(crate) struct Demand {
    pub(crate) results: Vec<Roi>,
    pub(crate) graphic: Roi,
    pub(crate) alpha: Roi,
    /// The tiles where the last result is the source graphic's own pixels, which
    /// the result takes from the drawing as they are; none when the last
    /// primitive does not leave them so.
    pub(crate) copied: Roi,
}

/// Where each of `filter`'s results is needed, run on `source` with lengths scaled by
/// `sx` and `sy`.
///
/// Read from the last primitive back: its result is needed everywhere, and each
/// primitive needs its inputs where the module's rules say. A graph holding a
/// primitive those rules do not cover needs everything everywhere. The demand
/// follows from the source's alpha and the graph alone, so the same drawing is
/// filtered alike whichever path draws it.
pub(crate) fn demand(filter: &Filter, source: &Pixmap, sx: f64, sy: f64) -> Demand {
    let (w, h) = (usize::from(source.width()), usize::from(source.height()));
    let primitives = filter.primitives();
    let all = || Demand {
        results: vec![Roi::all(w, h); primitives.len()],
        graphic: Roi::all(w, h),
        alpha: Roi::all(w, h),
        copied: Roi::none(w, h),
    };
    let covered = primitives.iter().all(|p| {
        matches!(
            p,
            Primitive::GaussianBlur { .. }
                | Primitive::Offset { .. }
                | Primitive::Morphology { .. }
                | Primitive::Merge { .. }
                | Primitive::Composite { .. }
                | Primitive::Blend { .. }
                | Primitive::Flood { .. }
                | Primitive::ColorMatrix { .. }
                | Primitive::ComponentTransfer { .. }
        )
    });
    if !covered || primitives.is_empty() {
        return all();
    }
    let mut out = Demand {
        results: vec![Roi::none(w, h); primitives.len()],
        graphic: Roi::none(w, h),
        alpha: Roi::none(w, h),
        copied: Roi::none(w, h),
    };
    // The tiles the source graphic covers opaquely, read only when a merge draws it
    // over another layer.
    let over_graphic = primitives.iter().any(|p| match p {
        Primitive::Merge { inputs } => inputs.iter().skip(1).any(|i| *i == Input::SourceGraphic),
        _ => false,
    });
    let opaque = if over_graphic {
        let data = source.data();
        Roi::tiles_where(w, h, |x, y| data[y * w + x].a == 255)
    } else {
        Vec::new()
    };
    // A last merge in sRGB whose top layer is the source graphic is that graphic
    // wherever it is opaque, and an opaque pixel of the drawing comes back from
    // sRGB planes as it went in: those tiles are copied, and nothing is computed
    // for them.
    let last = primitives.len() - 1;
    let copies = matches!(
        &primitives[last],
        Primitive::Merge { inputs } if inputs.last() == Some(&Input::SourceGraphic)
    ) && filter.space_of(last) == FilterSpace::Srgb
        && filter.subregion(last).is_none();
    if copies {
        out.copied.bits = opaque.clone();
    }
    out.results[last] = Roi::all(w, h).without(&out.copied.bits);
    for (i, p) in primitives.iter().enumerate().rev() {
        let need = out.results[i].clone();
        if need.is_none() {
            continue;
        }
        let mut add = |input: &Input, roi: &Roi| match input {
            Input::Result(j) => out.results[*j].union(roi),
            Input::SourceGraphic => out.graphic.union(roi),
            Input::SourceAlpha => out.alpha.union(roi),
        };
        match p {
            Primitive::Offset { input, dx, dy } => add(
                input,
                &need.moved_from((dx * sx).round() as isize, (dy * sy).round() as isize),
            ),
            // A box's running sum carries what it has added and taken away along the
            // whole line, rounding included, so a blur is computed on every line from its
            // start and reads its input everywhere.
            Primitive::GaussianBlur { input, .. } => add(input, &Roi::all(w, h)),
            Primitive::Morphology {
                input,
                radius_x,
                radius_y,
                ..
            } => match ops::morphology_window((*radius_x, *radius_y), (sx, sy), (w, h)) {
                Some((rx, ry)) => add(input, &need.grown(rx, ry)),
                None => add(input, &need),
            },
            Primitive::Merge { inputs } => {
                for (k, input) in inputs.iter().enumerate() {
                    if inputs[k + 1..].contains(&Input::SourceGraphic) {
                        add(input, &need.without(&opaque));
                    } else {
                        add(input, &need);
                    }
                }
            }
            _ => {
                for input in p.inputs() {
                    add(&input, &need);
                }
            }
        }
    }
    out
}

/// The pixel spans of the set tiles of a line of tiles, `side` pixels long.
fn runs(set: impl Iterator<Item = bool>, side: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (t, on) in set.enumerate() {
        if !on {
            continue;
        }
        let (a, b) = (t * TILE, ((t + 1) * TILE).min(side));
        match out.last_mut() {
            Some(last) if last.1 == a => last.1 = b,
            _ => out.push((a, b)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grown_roi_reaches_the_tiles_within_the_distance() {
        let mut roi = Roi::none(640, 640);
        roi.bits[5 * roi.cols + 5] = true;
        let grown = roi.grown(1, 65);
        assert!(grown.get(4, 5) && grown.get(6, 5) && grown.get(5, 3) && grown.get(5, 7));
        assert!(!grown.get(3, 5) && !grown.get(5, 2));
    }

    #[test]
    fn a_move_reads_where_the_pixels_come_from() {
        let mut roi = Roi::none(640, 640);
        roi.bits[5 * roi.cols + 5] = true;
        // Pixels 320..384 moved by 10 come from 310..374: tiles 4 and 5.
        let from = roi.moved_from(10, 0);
        assert!(from.get(4, 5) && from.get(5, 5) && !from.get(6, 5));
        // Moved by exactly a tile, they come from one tile.
        let from = roi.moved_from(0, -64);
        assert!(from.get(5, 6) && !from.get(5, 5) && !from.get(5, 7));
        // From past the plane, nothing is read, however far the move.
        assert!(roi.moved_from(1000, 0).is_none());
        assert!(roi.moved_from(isize::MAX, isize::MIN).is_none());
        assert!(roi.moved_from(isize::MIN, 0).is_none());
    }

    #[test]
    fn spans_join_touching_tiles_and_stop_at_the_side() {
        let mut roi = Roi::none(150, 64);
        roi.bits[1] = true;
        roi.bits[2] = true;
        assert_eq!(roi.spans()[0], vec![(64, 150)]);
        assert_eq!(roi.runs()[2], vec![(0, 64)]);
    }
}
