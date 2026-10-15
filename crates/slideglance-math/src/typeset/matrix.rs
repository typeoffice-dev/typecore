//! Laying out an OMML matrix (`m:m`) by the spacing PowerPoint gives it.
//!
//! The layout engine sets every `<mtable>` with fixed cell padding of its
//! own, which draws a matrix taller and wider than PowerPoint does. So a
//! table the OMML converter marked with [`MATRIX_CLASS`] is taken out of
//! the markup before the engine sees it (see [`super::parts`]): each cell
//! is typeset on its own through the same entry point as the whole
//! equation, and the cells are placed here.
//!
//! The rule, measured in PowerPoint (Cambria Math, 20pt and 40pt, 2x2 and
//! 3x3, digits, fractions, sub- and superscripts in cells):
//!
//! - Cells are set in the equation's own display style: a fraction in a
//!   cell takes the display shifts.
//! - Cells in a row share a baseline. Adjacent baselines are
//!   [`MIN_ROW_PITCH_EM`] apart, or further when the ink of the row above
//!   reaching down plus the ink of the row below reaching up plus
//!   [`ROW_GAP_EM`] needs more.
//! - Columns are as wide as their widest cell's advance and
//!   [`COLUMN_GAP_EM`] apart; the matrix has no padding outside its cells.
//! - The matrix's ink, from the top of its first row to the bottom of its
//!   last, is centred on the math axis; `m:baseJc` `top` puts the first
//!   row's baseline on the equation's instead, and `bot` (or `bottom`) the
//!   last row's.
//! - `m:rSp`, `m:rSpRule`, `m:cGp`, `m:cGpRule` and `m:cSp` change nothing:
//!   double row spacing, a 720 twip exact row spacing, a 720 twip column
//!   gap and every other value tried drew the same matrix as the default.

use roxmltree::Node;

use super::parts::{Placed, inner_markup, transform};
use super::{MathFace, Typeset, TypesetOptions, typeset_mathml_with};
use crate::MathError;

/// The class token the OMML converter puts on the `<mtable>` of an `m:m`.
pub const MATRIX_CLASS: &str = "omml-matrix";

/// The least distance between adjacent row baselines, in em: two rows of
/// digits are 23.52pt apart at 20pt and 47.04pt apart at 40pt.
pub(crate) const MIN_ROW_PITCH_EM: f64 = 1.176;

/// The white space between the ink of one row and the next when their
/// content is taller than [`MIN_ROW_PITCH_EM`] allows, in em: measured
/// between 0.306 and 0.322 over rows holding fractions and scripts at
/// 20pt and 40pt.
pub(crate) const ROW_GAP_EM: f64 = 0.315;

/// The white space between the advance boxes of adjacent columns, in em:
/// 20.05pt at 20pt and 39.96pt at 40pt.
pub(crate) const COLUMN_GAP_EM: f64 = 1.0;

/// Whether `node` is the `<mtable>` of an OMML matrix.
pub(super) fn is_matrix(node: Node) -> bool {
    node.is_element()
        && node.tag_name().name() == "mtable"
        && node
            .attribute("class")
            .is_some_and(|class| class.split_whitespace().any(|t| t == MATRIX_CLASS))
}

/// Lay one matrix out by the measured rule.
pub(super) fn lay_out(
    source: &str,
    table: Node,
    display: &str,
    options: TypesetOptions,
    face: &MathFace,
    warnings: &mut Vec<String>,
) -> Result<Placed, MathError> {
    let size = options.font_size_pt;
    let align: Vec<&str> = table
        .attribute("columnalign")
        .map(|a| a.split_whitespace().collect())
        .unwrap_or_default();

    let mut rows = Vec::new();
    for tr in table.children().filter(Node::is_element) {
        let mut cells = Vec::new();
        for td in tr.children().filter(Node::is_element) {
            let inner = inner_markup(source, td);
            let cell = typeset_mathml_with(
                &format!(
                    "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"{display}\">{inner}</math>"
                ),
                options,
                face,
            )?;
            warnings.extend(cell.warnings.iter().cloned());
            cells.push(cell);
        }
        rows.push(cells);
    }

    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![0.0_f64; columns];
    for row in &rows {
        for (j, cell) in row.iter().enumerate() {
            widths[j] = widths[j].max(cell.width);
        }
    }
    let gap = COLUMN_GAP_EM * size;
    let mut lefts = Vec::with_capacity(columns);
    let mut x = 0.0;
    for w in &widths {
        lefts.push(x);
        x += w + gap;
    }
    let width = if columns == 0 { 0.0 } else { x - gap };

    let extent = |row: &Vec<Typeset>| {
        row.iter().fold((0.0_f64, 0.0_f64), |(a, d), c| {
            (a.max(c.ascent), d.max(c.descent))
        })
    };
    let extents: Vec<(f64, f64)> = rows.iter().map(extent).collect();
    // Baselines measured from the top of the first row's ink.
    let mut baselines = Vec::with_capacity(rows.len());
    let mut y = extents.first().map_or(0.0, |e| e.0);
    for (i, e) in extents.iter().enumerate() {
        if i > 0 {
            let above = extents[i - 1].1;
            y += (MIN_ROW_PITCH_EM * size).max(above + ROW_GAP_EM * size + e.0);
        }
        baselines.push(y);
    }
    let height = y + extents.last().map_or(0.0, |e| e.1);
    // `m:baseJc`: the first or the last row's baseline is the matrix's,
    // or, by default, the ink is centred on the axis.
    let ascent = match table.attribute("align") {
        Some("top") => baselines.first().copied().unwrap_or(0.0),
        Some("bottom") => baselines.last().copied().unwrap_or(0.0),
        _ => height / 2.0 + face.axis_height_em() * size,
    };
    let descent = height - ascent;

    let mut drawables = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        for (j, cell) in row.into_iter().enumerate() {
            let slack = widths[j] - cell.width;
            let dx = lefts[j]
                + match align.get(j).or(align.last()).copied() {
                    Some("left") => 0.0,
                    Some("right") => slack,
                    _ => slack / 2.0,
                };
            let dy = baselines[i] - ascent;
            drawables.extend(
                cell.drawables
                    .into_iter()
                    .map(|d| transform(d, dx, dy, 1.0)),
            );
        }
    }
    Ok(Placed {
        width,
        ascent,
        descent,
        drawables,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeset::{Drawable, Glyph, MathFontSource, Rule, Typeset, typeset_omml_with};

    const SIZE: f64 = 20.0;

    fn set(latex: &str) -> Typeset {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        let omml = crate::latex_to_omml(latex).expect("the equation converts");
        typeset_omml_with(
            &omml,
            TypesetOptions {
                font_size_pt: SIZE,
                max_width_pt: None,
            },
            &face,
        )
        .expect("the equation typesets")
    }

    fn glyphs(t: &Typeset) -> Vec<&Glyph> {
        t.drawables
            .iter()
            .filter_map(|d| match d {
                Drawable::Glyph(g) => Some(g),
                Drawable::Rule(_) | Drawable::Line(_) => None,
            })
            .collect()
    }

    /// The distinct baselines of the glyphs, top first.
    fn baselines(t: &Typeset) -> Vec<f64> {
        let mut ys: Vec<f64> = glyphs(t).iter().map(|g| g.y).collect();
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        ys
    }

    fn close(actual: f64, expected: f64, what: &str) {
        assert!(
            (actual - expected).abs() < 0.01,
            "{what}: {actual} is not the measured {expected}"
        );
    }

    #[test]
    fn rows_of_digits_are_the_least_pitch_apart() {
        let t = set(r"\begin{matrix}1&2\\3&4\end{matrix}");
        let ys = baselines(&t);
        assert_eq!(ys.len(), 2, "{ys:?}");
        // 23.52pt at 20pt in PowerPoint.
        close(ys[1] - ys[0], 23.52, "row pitch");
    }

    #[test]
    fn three_rows_of_digits_keep_the_least_pitch() {
        let t = set(r"\begin{matrix}1&2&3\\4&5&6\\7&8&9\end{matrix}");
        let ys = baselines(&t);
        assert_eq!(ys.len(), 3, "{ys:?}");
        close(ys[1] - ys[0], 23.52, "first pitch");
        close(ys[2] - ys[1], 23.52, "second pitch");
    }

    #[test]
    fn columns_are_one_em_apart_between_advances() {
        let t = set(r"\begin{matrix}1&2\\3&4\end{matrix}");
        let mut row: Vec<&Glyph> = glyphs(&t);
        let top = baselines(&t)[0];
        row.retain(|g| (g.y - top).abs() < 1e-6);
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(row.len(), 2);
        // 20.05pt between the advance boxes at 20pt in PowerPoint.
        close(row[1].x - row[0].x, row[0].advance + 20.0, "column pitch");
    }

    #[test]
    fn tall_rows_are_their_ink_plus_the_row_gap_apart() {
        let t = set(r"\begin{matrix}\frac{1}{2}&1\\\frac{1}{2}&2\end{matrix}");
        let cell = set(r"\frac{1}{2}");
        // The second column's digits sit on the row baselines.
        let mut rows: Vec<f64> = glyphs(&t)
            .iter()
            .filter(|g| g.x > cell.width)
            .map(|g| g.y)
            .collect();
        rows.sort_by(f64::total_cmp);
        assert_eq!(rows.len(), 2, "{rows:?}");
        // The fraction's ink reaching down, 0.315em, its ink reaching up.
        close(
            rows[1] - rows[0],
            cell.descent + 0.315 * SIZE + cell.ascent,
            "row pitch",
        );
        // A fraction in a cell takes the display shifts, as it does alone.
        let numerator = baselines(&t)[0];
        let alone = baselines(&cell)[0];
        close(rows[0] - numerator, -alone, "numerator shift");
    }

    #[test]
    fn the_matrix_ink_is_centred_on_the_axis() {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        let t = set(r"\begin{matrix}1&2\\3&4\end{matrix}");
        close(
            (t.ascent - t.descent) / 2.0,
            face.axis_height_em() * SIZE,
            "centre above the baseline",
        );
        // No padding: the box starts at the first row's ink.
        let digit = set("12");
        close(baselines(&t)[0] - digit.ascent, -t.ascent, "ink top");
    }

    #[test]
    fn a_fence_stretches_around_the_placed_matrix() {
        let bare = set(r"\begin{matrix}1&2\\3&4\end{matrix}");
        let fenced = set(r"\begin{pmatrix}1&2\\3&4\end{pmatrix}");
        assert!(fenced.width > bare.width, "{} {}", fenced.width, bare.width);
        assert!(fenced.height() >= bare.height(), "{fenced:?}");
        assert!(glyphs(&fenced).len() > glyphs(&bare).len());
    }

    #[test]
    fn a_document_fill_of_any_colour_is_not_taken_for_a_matrix() {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        // A transparent fill whose colour spells an index, placed before
        // the matrix so it is the first fill the engine returns.
        let mathml = format!(
            "<math><mrow mathbackground=\"#5A000000\"><mi>x</mi></mrow>\
             <mtable class=\"{MATRIX_CLASS}\"><mtr><mtd><mn>1</mn></mtd></mtr></mtable></math>"
        );
        let t = typeset_mathml_with(
            &mathml,
            TypesetOptions {
                font_size_pt: SIZE,
                max_width_pt: None,
            },
            &face,
        )
        .expect("the equation typesets");
        let fills: Vec<&Rule> = t
            .drawables
            .iter()
            .filter_map(|d| match d {
                Drawable::Rule(r) if r.is_background => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 1, "{fills:?}");
        assert_eq!(fills[0].color.as_deref(), Some("#5A0000"));
        assert!(fills[0].opacity.abs() < 1e-9);
        // The matrix's digit is drawn after the x, not on the x's fill.
        let xs: Vec<f64> = glyphs(&t).iter().map(|g| g.x).collect();
        assert_eq!(xs.len(), 2, "{xs:?}");
        assert!(xs[1] >= fills[0].x + fills[0].w - 1e-6, "{xs:?} {fills:?}");
    }

    #[test]
    fn base_justification_puts_a_row_on_the_baseline() {
        let source = MathFontSource::bundled();
        let face = source.face().expect("the bundled face parses");
        let set_jc = |jc: &str| {
            let omml = format!(
                "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">\
                 <m:r><m:t>A</m:t></m:r><m:m><m:mPr><m:baseJc m:val=\"{jc}\"/></m:mPr>\
                 <m:mr><m:e><m:r><m:t>1</m:t></m:r></m:e></m:mr>\
                 <m:mr><m:e><m:r><m:t>2</m:t></m:r></m:e></m:mr>\
                 <m:mr><m:e><m:r><m:t>3</m:t></m:r></m:e></m:mr></m:m></m:oMath>"
            );
            typeset_omml_with(
                &omml,
                TypesetOptions {
                    font_size_pt: SIZE,
                    max_width_pt: None,
                },
                &face,
            )
            .expect("the equation typesets")
        };
        // PowerPoint: `top` sets the first row on the baseline of the A,
        // `bot` and `bottom` the last row.
        for (jc, row) in [("top", 0), ("bot", 2), ("bottom", 2)] {
            let t = set_jc(jc);
            let ys = baselines(&t);
            assert_eq!(ys.len(), 3, "{jc}: {ys:?}");
            close(ys[row], 0.0, jc);
        }
        let centred = set_jc("center");
        close(
            (centred.ascent - centred.descent) / 2.0,
            face.axis_height_em() * SIZE,
            "center",
        );
    }
}
