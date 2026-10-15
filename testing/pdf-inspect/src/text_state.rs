//! The state a content stream's text operators read and change: the
//! matrices, and the graphics and text state `q` saves and `Q` restores.

use crate::paint::Bounds;

/// `[a b c d e f]`: a point `(x, y)` maps to `(a x + c y + e, b x + d y + f)`.
pub(crate) type Matrix = [f64; 6];

pub(crate) const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `first` then `second`: the matrix that maps through `first` and then
/// through `second`.
pub(crate) fn multiply(first: &Matrix, second: &Matrix) -> Matrix {
    let (m, n) = (first, second);
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

pub(crate) fn apply(matrix: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (
        matrix[0] * x + matrix[2] * y + matrix[4],
        matrix[1] * x + matrix[3] * y + matrix[5],
    )
}

/// The graphics state the reader tracks: the CTM and the text state,
/// both saved by `q` and restored by `Q`.
#[derive(Debug, Clone)]
pub(crate) struct State {
    pub(crate) ctm: Matrix,
    pub(crate) char_spacing: f64,
    pub(crate) word_spacing: f64,
    /// `Tz` / 100.
    pub(crate) horizontal_scale: f64,
    pub(crate) leading: f64,
    pub(crate) font: Option<String>,
    pub(crate) font_size: f64,
    pub(crate) rise: f64,
    pub(crate) render_mode: i64,
    /// The device-space bounds of the clip path in force, when one was
    /// set; see [`crate::paint`].
    pub(crate) clip: Option<Bounds>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            ctm: IDENTITY,
            char_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            font: None,
            font_size: 0.0,
            rise: 0.0,
            render_mode: 0,
            clip: None,
        }
    }
}

/// The text matrices, alive between `BT` and `ET`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Text {
    pub(crate) matrix: Matrix,
    pub(crate) line: Matrix,
}

impl Text {
    pub(crate) fn new() -> Self {
        Self {
            matrix: IDENTITY,
            line: IDENTITY,
        }
    }

    pub(crate) fn next_line(&mut self, tx: f64, ty: f64) {
        self.line = multiply(&[1.0, 0.0, 0.0, 1.0, tx, ty], &self.line);
        self.matrix = self.line;
    }

    pub(crate) fn advance(&mut self, tx: f64, ty: f64) {
        self.matrix = multiply(&[1.0, 0.0, 0.0, 1.0, tx, ty], &self.matrix);
    }
}
