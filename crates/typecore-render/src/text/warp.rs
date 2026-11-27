//! A `WordArt` body's bent glyphs painted: each glyph's outline filled with
//! its run's colour, or with its run's gradient, pattern or picture laid over
//! the box of every warped glyph (SlideGlance 1's `emit` of `text/warp_path.rs`). A warped
//! glyph takes no outline, bold stroke, highlight, line or effect, as
//! SlideGlance 1's path mode drew none.

use slideglance_draw::{DisplayList, Fill, FillRule, Item, Paint, PathItem};
use typecore_text::applied::ParagraphPaint;
use typecore_text::drawn::DrawnWarp;

use super::fill::RunFills;
use super::paint::text_color;
use crate::error::RenderError;
use crate::fill::Notes;

/// The items of `warped`, each glyph painted as `paints` state its run; a run
/// stating no fill draws nothing.
pub(crate) fn warp_items(
    warped: &DrawnWarp,
    paints: &[ParagraphPaint<'_>],
    (fills, list): (&RunFills<'_>, &mut DisplayList),
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::with_capacity(warped.glyphs.len());
    for glyph in &warped.glyphs {
        let paint = paints
            .get(glyph.paragraph)
            .and_then(|p| p.runs.get(glyph.run))
            .cloned()
            .unwrap_or_default();
        let over = match (&paint.fill, warped.ink) {
            (Some(fill), Some(ink)) => fills.over(fill, ink, list, notes)?,
            _ => None,
        };
        let Some(paint) = over.or_else(|| text_color(&paint).map(Paint::Solid)) else {
            continue;
        };
        items.push(Item::Path(PathItem::filled(
            glyph.outline.clone(),
            Fill {
                paint,
                rule: FillRule::NonZero,
            },
        )));
    }
    Ok(items)
}
