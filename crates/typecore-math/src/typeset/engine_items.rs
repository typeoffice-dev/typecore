//! The layout engine's lines and fills as drawables.

use super::*;

/// The engine's line item as a drawable: `ends` is `[x1, y1, x2, y2]`.
pub(super) fn line(ends: [f32; 4], thickness: f32, color: Option<Color>) -> Drawable {
    let [x1, y1, x2, y2] = ends.map(f64::from);
    let (color, opacity) = split_color(color);
    Drawable::Line(Line {
        x1,
        y1,
        x2,
        y2,
        thickness: f64::from(thickness),
        color,
        opacity,
    })
}

/// Draw a fill the layout engine returned at `rect` (x, y, w, h): the
/// placed part its slot names, or the document's own fill.
///
/// # Errors
///
/// [`MathError::Unsupported`] for a fill no slot names. Every fill in the
/// markup was numbered, so such a fill is one the engine painted without
/// the markup asking; the equation is refused rather than guessed at.
pub(super) fn draw_fill(
    slots: &slots::Slots,
    placed: &mut [Option<parts::Placed>],
    rect: [f64; 4],
    color: Color,
    drawables: &mut Vec<Drawable>,
) -> Result<(), MathError> {
    let [x, y, w, h] = rect;
    match slots.get(color) {
        Some(slots::Slot::Part(index)) => {
            if let Some(part) = placed.get_mut(*index).and_then(Option::take) {
                drawables.extend(part.place_at(x, y, w, h));
            }
        }
        Some(slots::Slot::Document(Some(fill))) => {
            let (color, opacity) = split_color(Some(*fill));
            drawables.push(Drawable::Rule(Rule {
                x,
                y,
                w,
                h,
                color,
                opacity,
                is_background: true,
            }));
        }
        Some(slots::Slot::Document(None)) => {}
        None => {
            return Err(MathError::Unsupported(format!(
                "the layout engine returned a fill the markup did not ask for: {color:?}"
            )));
        }
    }
    Ok(())
}

/// Split a layout colour into the `#rrggbb` a renderer writes and the
/// alpha it writes separately. `None` means the surrounding text's
/// colour, which the renderer supplies.
pub(super) fn split_color(color: Option<Color>) -> (Option<String>, f64) {
    match color {
        None => (None, 1.0),
        Some(c) => (
            Some(format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)),
            f64::from(c.a) / 255.0,
        ),
    }
}
